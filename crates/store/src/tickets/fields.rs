//! The fields `nxs ticket update --set` sets (RFC 0002, "The ticket"), and the checks of their
//! values that need no database. A field is named by its JSON name, or by the word `create`'s
//! flag uses for it (`defer`, `dod`), as v1's `update --set` took `create`'s words. The fields
//! `nxs` writes itself, those another command writes and the relations are not settable: each is
//! refused with what writes it instead.

use super::check::{is_identity, priority, TYPES};
use super::time::is_time;
use super::TicketError;

/// A field `--set` sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Type,
    Title,
    Description,
    Design,
    CompletionCriterion,
    Priority,
    Due,
    DeferUntil,
    Assignee,
    Parent,
}

/// What a field is set to: a text, a priority's ordinal, a parent's key, or nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Setting {
    Text(String),
    Priority(i64),
    /// The parent, by key or object id, resolved once the database is open.
    Parent(String),
    Clear,
}

impl Field {
    /// The field's JSON name.
    pub fn name(self) -> &'static str {
        match self {
            Field::Type => "type",
            Field::Title => "title",
            Field::Description => "description",
            Field::Design => "design",
            Field::CompletionCriterion => "completion_criterion",
            Field::Priority => "priority",
            Field::Due => "due",
            Field::DeferUntil => "defer_until",
            Field::Assignee => "assignee",
            Field::Parent => "parent",
        }
    }

    /// The field's stored name.
    pub fn stored(self) -> &'static str {
        match self {
            Field::CompletionCriterion => "completionCriterion",
            Field::DeferUntil => "deferUntil",
            other => other.name(),
        }
    }
}

/// Why a name that is no field of a ticket is refused: the settable fields, by their JSON names.
const NO_FIELD: &str = "it is no settable field of a ticket; the settable fields are type, title, \
                        description, design, completion_criterion (dod), priority, due, \
                        defer_until (defer), assignee and parent";

/// The field `--set` names `name`, or why it does not set it.
fn field(name: &str) -> Result<Field, TicketError> {
    let hint = match name {
        "type" => return Ok(Field::Type),
        "title" => return Ok(Field::Title),
        "description" => return Ok(Field::Description),
        "design" => return Ok(Field::Design),
        "completion_criterion" | "dod" => return Ok(Field::CompletionCriterion),
        "priority" => return Ok(Field::Priority),
        "due" => return Ok(Field::Due),
        "defer_until" | "defer" => return Ok(Field::DeferUntil),
        "assignee" => return Ok(Field::Assignee),
        "parent" => return Ok(Field::Parent),
        "key" | "id" => "a ticket's key and object id are written once, when it is created",
        "v1_id" | "v1Id" => "a moved ticket's v1 id is written once, by the move from v1",
        "created_at" | "createdAt" | "created_by" | "createdBy" | "updated_at" | "updatedAt"
        | "updated_by" | "updatedBy" => "nxs writes it itself, on every write",
        "status" | "resolution" | "closed_at" | "closedAt" | "closing_comment"
        | "closingComment" | "replaced_by" | "replacedBy" => {
            "nxs ticket claim, close and reopen write it"
        }
        "archived_at" | "archivedAt" => "nxs ticket archive and unarchive write it",
        "labels" => "--add-label and --remove-label change the labels",
        "deps" | "depends_on" | "dependsOn" => "--add-dep and --remove-dep change the dependencies",
        "contributes_to" | "contributesTo" => {
            "--add-contributes and --remove-contributes change them"
        }
        "mentions" => "--add-mention and --remove-mention change them",
        _ => NO_FIELD,
    };
    Err(TicketError::NotSettable {
        field: name.to_owned(),
        hint,
    })
}

/// The fields of `set`, each with its checked value, in the order given. A field set twice, under
/// its name or an alias, is refused.
pub(super) fn settings(set: &[(String, String)]) -> Result<Vec<(Field, Setting)>, TicketError> {
    let mut list: Vec<(Field, Setting)> = Vec::new();
    for (name, value) in set {
        let field = field(name)?;
        if list.iter().any(|(f, _)| *f == field) {
            return Err(TicketError::SetTwice {
                field: field.name(),
            });
        }
        list.push((field, setting(field, value)?));
    }
    Ok(list)
}

/// `value` checked as `create` checks it; an empty value clears an optional field.
fn setting(field: Field, value: &str) -> Result<Setting, TicketError> {
    let required = matches!(field, Field::Type | Field::Title | Field::Description);
    if value.trim().is_empty() {
        return if required {
            Err(TicketError::Missing {
                field: field.name(),
            })
        } else if value.is_empty() {
            Ok(Setting::Clear)
        } else {
            refuse_blank(field, value)
        };
    }
    let text = || Setting::Text(value.to_owned());
    match field {
        Field::Type if !TYPES.contains(&value) => Err(TicketError::NotAType {
            text: value.to_owned(),
        }),
        Field::Title if value.contains(['\n', '\r']) => Err(TicketError::TitleNotOneLine),
        Field::Priority => Ok(Setting::Priority(priority(value)?)),
        Field::Due | Field::DeferUntil if !is_time(value) => Err(TicketError::NotATime {
            field: if field == Field::Due { "due" } else { "defer" },
            text: value.to_owned(),
        }),
        Field::Assignee if !is_identity(value) => Err(TicketError::NotAnIdentity {
            text: value.to_owned(),
        }),
        Field::Parent => Ok(Setting::Parent(value.to_owned())),
        _ => Ok(text()),
    }
}

/// A blank value that is not empty: a text field keeps it as written; any other is refused as its
/// value would be.
fn refuse_blank(field: Field, value: &str) -> Result<Setting, TicketError> {
    match field {
        Field::Design | Field::CompletionCriterion => Ok(Setting::Text(value.to_owned())),
        Field::Priority => Err(TicketError::NotAPriority {
            text: value.to_owned(),
        }),
        Field::Due | Field::DeferUntil => Err(TicketError::NotATime {
            field: if field == Field::Due { "due" } else { "defer" },
            text: value.to_owned(),
        }),
        Field::Assignee => Err(TicketError::NotAnIdentity {
            text: value.to_owned(),
        }),
        _ => Err(TicketError::Key(super::keys::KeyError::KeyNotFound {
            key: value.to_owned(),
        })),
    }
}
