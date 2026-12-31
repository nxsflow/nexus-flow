//! Creating a request and commenting on it (RFC 0009, "The request", "Addressed to a repository",
//! "The thread"): each checks first and then writes one object of the coordination space through
//! the store's one write path, so a refusal writes nothing.
//!
//! **Creating.** [`create_request`] addresses the request to the repository record its `to`
//! names, which must not have left the group, from the record of the repository acted for. It
//! mints the key with the goals' keys, and writes the request `open`, with `openedBy` the member
//! the database runs as and `openedAt` and `statusAt` the same instant, to the second.
//!
//! **Commenting.** [`comment_request`] writes a thread entry of kind `comment`, with `author` the
//! member and `at` the instant to the microsecond, so the entries of one second keep the order
//! they were written in. No function changes or deletes an entry.

use nocentraldb::Value;

use super::read::{detail, resolve, COMMENTS};
use super::side::Group;
use super::{NewRequest, Repository, RequestDetail, RequestError, RequestStatus};
use crate::coordination_keys::{self, GOALS, REQUESTS};
use crate::opened::Opened;
use crate::tickets::keys::KeyError;
use crate::tickets::time;

/// Checks `new` and writes it, as the repository `own` asks it, into the coordination space;
/// returns it as `show` gives it.
pub async fn create_request(
    opened: &Opened,
    own: &Repository,
    new: NewRequest,
) -> Result<RequestDetail, RequestError> {
    check_title(&new.title)?;
    let group = Group::of(opened).await?;
    group.refuse_left(own)?;
    let from = *group
        .own(own)
        .first()
        .ok_or_else(|| RequestError::NotInGroup {
            space: own.space.clone(),
        })?;
    let to = super::repositories::named(opened, &new.to).await?;
    if to.left {
        return Err(RequestError::RepositoryLeft { name: to.name });
    }
    let to = group
        .records
        .iter()
        .find(|r| r.repository == to)
        .map(|r| r.id)
        .ok_or_else(|| RequestError::RepositoryLeft {
            name: new.to.clone(),
        })?;
    let goal = match new.goal.as_deref() {
        Some(text) => Some(goal(opened, &group, text).await?),
        None => None,
    };
    let me = group.me().await?.to_string();
    let key = coordination_keys::mint(opened, &group.id)
        .await?
        .to_string();
    let now = time::now();
    let body = new.body.unwrap_or_default();
    let mut created = None;
    opened
        .write(&group.id, |w| {
            let mut values = vec![
                ("key", Value::from(key.as_str())),
                ("title", Value::from(new.title.as_str())),
                ("body", Value::from(body.as_str())),
                ("from", Value::from(from)),
                ("to", Value::from(to)),
                ("status", Value::from(RequestStatus::Open.as_str())),
                ("openedBy", Value::from(me.as_str())),
                ("openedAt", Value::from(now.as_str())),
                ("statusAt", Value::from(now.as_str())),
            ];
            if let Some(goal) = goal {
                values.push(("goal", Value::from(goal)));
            }
            created = Some(w.create(REQUESTS, values)?);
            Ok(())
        })
        .await?;
    let id = created.expect("the request is created in the change");
    detail(opened, &group, own, id).await
}

/// Writes the comment `body` into the thread of the request `request`, by key or object id, and
/// returns the request as `show` gives it, as the repository `own` sees it.
pub async fn comment_request(
    opened: &Opened,
    own: &Repository,
    request: &str,
    body: &str,
) -> Result<RequestDetail, RequestError> {
    if body.trim().is_empty() {
        return Err(RequestError::Missing { field: "body" });
    }
    let group = Group::of(opened).await?;
    group.refuse_left(own)?;
    let id = resolve(opened, &group, request).await?;
    let me = group.me().await?.to_string();
    let at = time::now_micros();
    opened
        .write(&group.id, |w| {
            w.create(
                COMMENTS,
                [
                    ("request", Value::from(id)),
                    ("kind", Value::from("comment")),
                    ("body", Value::from(body)),
                    ("author", Value::from(me.as_str())),
                    ("at", Value::from(at.as_str())),
                ],
            )
            .map(drop)
        })
        .await?;
    detail(opened, &group, own, id).await
}

/// The title is one line and not blank.
fn check_title(title: &str) -> Result<(), RequestError> {
    if title.trim().is_empty() {
        return Err(RequestError::Missing { field: "title" });
    }
    if title.contains(['\n', '\r']) {
        return Err(RequestError::TitleNotOneLine);
    }
    Ok(())
}

/// The object id of the goal of the coordination space `text` names, by key or object id. A goal
/// of the repository space is refused: a request serves a coordination goal only.
async fn goal(
    opened: &Opened,
    group: &Group<'_>,
    text: &str,
) -> Result<nocentraldb::ObjectId, RequestError> {
    let not_found = || RequestError::GoalNotFound {
        goal: text.to_owned(),
    };
    match coordination_keys::resolve(opened, &group.id, text).await {
        Ok(keyed) if keyed.collection == GOALS => Ok(keyed.id),
        Ok(_) | Err(KeyError::KeyNotFound { .. }) => {
            match crate::goals::repository_goal(opened, text).await {
                Some((key, title)) => Err(RequestError::RepositoryGoal { key, title }),
                None => Err(not_found()),
            }
        }
        Err(e) => Err(e.into()),
    }
}
