//! The write commands in a terminal (NXS-331, card B4): `create`, `update`, `claim`, `close`,
//! `reopen`, `work`, `ref`, `note`, and `nxs request link` and `unlink` print one line, a `✓`, the verb and the key, and `create`
//! its branch name on a second line. JSON and Markdown print the ticket, or the note, as before.

use serde::{Serialize, Serializer};

use super::{show, NoteRow, Record};
use crate::output::{Render, Style};

/// What a write command did to the ticket it prints.
pub enum Verb {
    /// `create`, with the new ticket's branch name.
    Created {
        branch: String,
    },
    Updated,
    Claimed,
    Closed,
    Reopened,
    /// `work`, with the URL or the branch it linked.
    Linked {
        link: String,
    },
    /// `nxs request link`.
    LinkedRequest,
    /// `nxs request unlink`.
    UnlinkedRequest,
    /// `ref`, with the kind of the reference, its target as given, and whether it was removed.
    Referenced {
        kind: String,
        target: String,
        removed: bool,
    },
}

/// A ticket a write command changed, as it prints it.
pub struct Done {
    pub verb: Verb,
    pub record: Record,
}

impl Serialize for Done {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.record.serialize(serializer)
    }
}

impl Render for Done {
    fn markdown(&self) -> String {
        self.record.markdown()
    }

    fn pretty(&self, style: &Style) -> String {
        let row = &self.record.row;
        let key = style.ticket(&row.key);
        match &self.verb {
            Verb::Created { branch } => {
                let mut about = vec![style.kind(&row.kind)];
                if row.priority.is_some() {
                    about.push(style.priority(row.priority));
                }
                format!(
                    "{}\n  {}  {branch}\n",
                    done(
                        style,
                        &format!("Created {key}  {}  {}", about.join(" · "), row.title)
                    ),
                    style.dim("branch")
                )
            }
            Verb::Updated => line(style, &format!("Updated {key}  {}", row.title)),
            Verb::Claimed => {
                let holder = row
                    .assignee
                    .as_ref()
                    .map_or_else(String::new, |h| format!(", held by {}", h.name()));
                line(style, &format!("Claimed {key} — in progress{holder}"))
            }
            Verb::Closed => {
                let resolution = row.resolution.as_deref().unwrap_or("done");
                let mut text = format!("Closed {key} as {resolution}");
                if let Some(by) = &self.record.replaced_by {
                    text.push_str(&format!(" — replaced by {}", style.ticket(by)));
                } else if let Some(work) = self.record.work.last() {
                    text.push_str(&format!(" — work: {}", show::link(work)));
                }
                line(style, &text)
            }
            Verb::Reopened => line(style, &format!("Reopened {key} — open")),
            Verb::Linked { link } => {
                let linked = self
                    .record
                    .work
                    .iter()
                    .find(|w| w.url.as_ref() == Some(link) || w.branch.as_ref() == Some(link))
                    .map_or_else(|| link.clone(), show::link);
                line(style, &format!("Linked {linked} to {key}"))
            }
            Verb::LinkedRequest => {
                let request = self.record.row.request.as_ref();
                let key_of = request
                    .and_then(|r| r.key.clone())
                    .or_else(|| request.map(|r| r.id.clone()))
                    .unwrap_or_default();
                let mut text = format!("Linked {key} to request {}", style.ticket(&key_of));
                if let Some(relation) = request.and_then(|r| r.relation.as_ref()) {
                    text.push_str(&format!(" — {relation}"));
                }
                line(style, &text)
            }
            Verb::UnlinkedRequest => line(style, &format!("Unlinked {key} from its request")),
            Verb::Referenced {
                kind,
                target,
                removed: true,
            } => line(style, &format!("{key} no longer {kind} {target}")),
            Verb::Referenced { kind, target, .. } => {
                let named = self
                    .record
                    .references
                    .iter()
                    .find(|r| r.kind == *kind && target.ends_with(&r.id))
                    .and_then(|r| r.label.clone())
                    .unwrap_or_else(|| target.clone());
                line(style, &format!("{key} {kind} {named}"))
            }
        }
    }
}

/// A note `note` added to the ticket `key`, as it prints it.
pub struct Noted {
    pub key: String,
    pub note: NoteRow,
}

impl Serialize for Noted {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.note.serialize(serializer)
    }
}

impl Render for Noted {
    fn markdown(&self) -> String {
        self.note.markdown()
    }

    fn pretty(&self, style: &Style) -> String {
        line(
            style,
            &format!("Added a note to {}", style.ticket(&self.key)),
        )
    }
}

/// `text` after a `✓`, on a line of its own.
pub(in crate::cmd::ticket) fn line(style: &Style, text: &str) -> String {
    format!("{}\n", done(style, text))
}

/// `text` after a `✓`, in green.
fn done(style: &Style, text: &str) -> String {
    style.ok(&format!("✓ {text}"))
}
