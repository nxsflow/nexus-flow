//! The history of a factory text (RFC 0013, "Changing a rule"): a `factoryChange` records the
//! unified diff of the Markdown from the text before to the text after, with three lines of
//! context, and an earlier text is rebuilt by applying the diffs backwards from the current one.
//! [`unified`] writes a diff with `similar`; [`revert`] applies one backwards, and refuses a diff
//! whose lines do not stand in the text where it says, instead of guessing.

use std::fmt;

use similar::TextDiff;

/// The lines of context around each change.
const CONTEXT: usize = 3;

/// The marker after a line that ends the text without a newline.
const NO_NEWLINE: &str = "\\ No newline at end of file";

/// The unified diff from `before` to `after`, hunks only, with three lines of context; empty when
/// the two are the same.
pub fn unified(before: &str, after: &str) -> String {
    TextDiff::from_lines(before, after)
        .unified_diff()
        .context_radius(CONTEXT)
        .missing_newline_hint(true)
        .to_string()
}

/// The text before the change, from the text `after` it and the change's unified `diff`.
pub fn revert(after: &str, diff: &str) -> Result<String, DiffError> {
    let lines: Vec<&str> = after.split_inclusive('\n').collect();
    let mut out = String::with_capacity(after.len());
    let mut at = 0usize;
    for hunk in hunks(diff)? {
        let start = if hunk.after_len == 0 {
            hunk.after_start
        } else {
            hunk.after_start.saturating_sub(1)
        };
        if start < at || start + hunk.after.len() > lines.len() {
            return Err(DiffError::DoesNotFit {
                line: hunk.after_start,
            });
        }
        for line in &lines[at..start] {
            out.push_str(line);
        }
        if lines[start..start + hunk.after.len()] != hunk.after {
            return Err(DiffError::DoesNotFit {
                line: hunk.after_start,
            });
        }
        for line in &hunk.before {
            out.push_str(line);
        }
        at = start + hunk.after.len();
    }
    for line in &lines[at.min(lines.len())..] {
        out.push_str(line);
    }
    Ok(out)
}

/// The text a change recorded and the text before it, from `after`, a text that holds the
/// recorded one in another form with the same lines, such as with a table's padding gone, and the
/// change's unified `diff`: each hunk's lines on either side, put at the lines where it stands,
/// with `after`'s lines between them. Nothing is checked but that each hunk stands within `after`;
/// the caller checks the result against the versions the change recorded (NXS-674).
pub fn restore(after: &str, diff: &str) -> Result<(String, String), DiffError> {
    let lines: Vec<&str> = after.split_inclusive('\n').collect();
    let (mut recorded, mut before) = (String::new(), String::new());
    let mut at = 0usize;
    for hunk in hunks(diff)? {
        let start = if hunk.after_len == 0 {
            hunk.after_start
        } else {
            hunk.after_start.saturating_sub(1)
        };
        if start < at || start + hunk.after.len() > lines.len() {
            return Err(DiffError::DoesNotFit {
                line: hunk.after_start,
            });
        }
        for line in &lines[at..start] {
            recorded.push_str(line);
            before.push_str(line);
        }
        hunk.after.iter().for_each(|l| recorded.push_str(l));
        hunk.before.iter().for_each(|l| before.push_str(l));
        at = start + hunk.after.len();
    }
    for line in &lines[at.min(lines.len())..] {
        recorded.push_str(line);
        before.push_str(line);
    }
    Ok((recorded, before))
}

/// One hunk: where it stands in the text after, and its lines on either side, each with its
/// newline unless the text ends there without one.
struct Hunk {
    after_start: usize,
    after_len: usize,
    before: Vec<String>,
    after: Vec<String>,
}

/// Which side a line of a hunk belongs to.
#[derive(Clone, Copy)]
enum Side {
    Both,
    Before,
    After,
}

fn hunks(diff: &str) -> Result<Vec<Hunk>, DiffError> {
    let mut out: Vec<Hunk> = Vec::new();
    let mut last: Option<Side> = None;
    for (n, line) in diff.lines().enumerate() {
        let malformed = || DiffError::Malformed { line: n + 1 };
        // File headers stand before the first hunk; within one, such a line is a line of text.
        if out.is_empty() && (line.starts_with("--- ") || line.starts_with("+++ ")) {
            continue;
        }
        if let Some(header) = line.strip_prefix("@@ ") {
            let (after_start, after_len) = range(header).ok_or_else(malformed)?;
            out.push(Hunk {
                after_start,
                after_len,
                before: Vec::new(),
                after: Vec::new(),
            });
            last = None;
            continue;
        }
        let hunk = out.last_mut().ok_or_else(malformed)?;
        if line == NO_NEWLINE {
            let side = last.ok_or_else(malformed)?;
            let strip = |lines: &mut Vec<String>| {
                if let Some(l) = lines.last_mut() {
                    l.pop();
                }
            };
            match side {
                Side::Both => {
                    strip(&mut hunk.before);
                    strip(&mut hunk.after);
                }
                Side::Before => strip(&mut hunk.before),
                Side::After => strip(&mut hunk.after),
            }
            continue;
        }
        let (side, text) = match line.split_at_checked(1) {
            Some((" ", text)) => (Side::Both, text),
            Some(("-", text)) => (Side::Before, text),
            Some(("+", text)) => (Side::After, text),
            _ if line.is_empty() => (Side::Both, ""),
            _ => return Err(malformed()),
        };
        let text = format!("{text}\n");
        match side {
            Side::Both => {
                hunk.before.push(text.clone());
                hunk.after.push(text);
            }
            Side::Before => hunk.before.push(text),
            Side::After => hunk.after.push(text),
        }
        last = Some(side);
    }
    Ok(out)
}

/// The start and length of the text after, from a hunk header's `-a,b +c,d @@`.
fn range(header: &str) -> Option<(usize, usize)> {
    let after = header.split(' ').find_map(|part| part.strip_prefix('+'))?;
    let mut parts = after.splitn(2, ',');
    let start = parts.next()?.parse().ok()?;
    let len = match parts.next() {
        Some(len) => len.parse().ok()?,
        None => 1,
    };
    header.contains(" @@").then_some((start, len))
}

/// Why a diff could not be applied backwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffError {
    /// The line `line` of the diff is no line of a unified diff.
    Malformed { line: usize },
    /// The hunk at line `line` of the text after does not stand there.
    DoesNotFit { line: usize },
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiffError::Malformed { line } => {
                write!(f, "line {line} of the change's diff is no line of a unified diff")
            }
            DiffError::DoesNotFit { line } => write!(
                f,
                "the change's diff does not fit the text at line {line}: the history is broken there"
            ),
        }
    }
}

impl std::error::Error for DiffError {}
