//! The checks of `nxs status write` that need no read (RFC 0007, "Writing a note"): the note's
//! texts, its day, zone and period, its lines' targets as written, its secrets, the writer's role
//! and a health override's reason. Every check runs before the write.

use super::health::Health;
use super::lines::{ItemKind, TEXT_LIMIT};
use super::note::{NewStatusNote, NewTarget};
use super::{period, secrets, StatusError};
use crate::decisions::date::is_date;
use crate::tickets::time::{at, seconds};

/// The roles whose members write notes (RFC 0007, NEX-68).
const WRITERS: [&str; 3] = ["pm", "owner", "developer"];

/// The note's period as RFC 3339 in UTC, `(since, until)`.
pub(super) type Span = (String, String);

/// Checks what `new` holds on its own, and returns its period in UTC.
pub(super) fn note(new: &NewStatusNote) -> Result<Span, StatusError> {
    line("headline", &new.headline)?;
    if let Some(why) = &new.health_why {
        line("health_why", why)?;
    }
    if !is_date(&new.date) {
        return Err(StatusError::NotADate {
            text: new.date.clone(),
        });
    }
    period::time_zone(&new.time_zone)?;
    let time = |field: &'static str, text: &str| {
        seconds(text).ok_or_else(|| StatusError::NotATime {
            field,
            text: text.to_owned(),
        })
    };
    let since = time("since", &new.since)?;
    let until = time("until", &new.until)?;
    if since >= until {
        return Err(StatusError::SinceNotBeforeUntil {
            since: at(since),
            until: at(until),
        });
    }
    for (i, item) in new.items.iter().enumerate() {
        if let ItemKind::Unknown(_) = item.kind {
            return Err(StatusError::UnknownKind {
                field: format!("items[{i}].kind"),
            });
        }
        one_line(&format!("items[{i}].text"), &item.text)?;
        match &item.target {
            Some(NewTarget::Pr(url)) => {
                pr_label(url)
                    .map(|_| ())
                    .ok_or_else(|| StatusError::NotAnHttpsUrl {
                        field: format!("items[{i}].target"),
                        text: url.clone(),
                    })?
            }
            Some(NewTarget::Elsewhere(e)) => {
                line(&format!("items[{i}].label"), &e.label)?;
                let ids = e.space.parse::<crate::id::SpaceId>().is_ok()
                    && e.id.parse::<nocentraldb::ObjectId>().is_ok();
                if !ids {
                    return Err(StatusError::UnknownTarget {
                        field: format!("items[{i}].target"),
                        text: format!("{}/{}", e.space, e.id),
                    });
                }
            }
            Some(NewTarget::ElsewhereKey { key, .. }) => line(&format!("items[{i}].key"), key)?,
            Some(NewTarget::Ticket(_) | NewTarget::Decision(_)) | None => {}
        }
    }
    no_secret(new)?;
    Ok((at(since), at(until)))
}

/// The label of a pull request's URL: `#<n>` for a URL that ends in `/pull/<n>`, else the URL;
/// `None` when it is not an `https` URL.
pub(super) fn pr_label(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    if rest.is_empty() || url.chars().any(char::is_whitespace) {
        return None;
    }
    let number = url
        .rsplit_once("/pull/")
        .map(|(_, n)| n.trim_end_matches('/'))
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    Some(match number {
        Some(n) => format!("#{n}"),
        None => url.to_owned(),
    })
}

/// Whether the member whose role record names `role` writes notes.
pub(super) fn writer(role: Option<&str>) -> Result<(), StatusError> {
    match role.map(str::trim) {
        Some(role) if WRITERS.contains(&role) => Ok(()),
        _ => Err(StatusError::WriterNotAllowed {
            role: role.map(str::to_owned),
        }),
    }
}

/// The health stored: the writer's, which needs a reason when it differs from `computed`, or
/// else the computed one. A reason without an override is not stored.
pub(super) fn health(
    given: Option<Health>,
    why: Option<&str>,
    computed: Option<Health>,
) -> Result<(Option<Health>, Option<String>), StatusError> {
    match given {
        None => Ok((computed, None)),
        Some(health) if Some(health) == computed => Ok((computed, None)),
        Some(health) => match why.filter(|w| !w.trim().is_empty()) {
            Some(why) => Ok((Some(health), Some(why.to_owned()))),
            None => Err(StatusError::OverrideNeedsReason { health, computed }),
        },
    }
}

fn no_secret(new: &NewStatusNote) -> Result<(), StatusError> {
    secrets::check("headline", &new.headline)?;
    secrets::check("body", &new.body)?;
    if let Some(why) = &new.health_why {
        secrets::check("health_why", why)?;
    }
    for (i, item) in new.items.iter().enumerate() {
        secrets::check(&format!("items[{i}].text"), &item.text)?;
        let label = match &item.target {
            Some(NewTarget::Elsewhere(e)) => Some(e.label.as_str()),
            Some(
                NewTarget::Ticket(t)
                | NewTarget::Decision(t)
                | NewTarget::Pr(t)
                | NewTarget::ElsewhereKey { key: t, .. },
            ) => Some(t.as_str()),
            None => None,
        };
        if let Some(label) = label {
            secrets::check(&format!("items[{i}].label"), label)?;
        }
    }
    Ok(())
}

/// A text that is present and one line of at most 200 characters.
fn line(field: &str, text: &str) -> Result<(), StatusError> {
    if text.trim().is_empty() {
        return Err(StatusError::Empty {
            field: field.to_owned(),
        });
    }
    one_line(field, text)
}

/// A text that is one line of at most 200 characters.
fn one_line(field: &str, text: &str) -> Result<(), StatusError> {
    if text.contains(['\n', '\r']) {
        return Err(StatusError::NotOneLine {
            field: field.to_owned(),
        });
    }
    if text.chars().count() > TEXT_LIMIT {
        return Err(StatusError::TooLong {
            field: field.to_owned(),
            limit: TEXT_LIMIT,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pm_owner_and_developer_write_notes() {
        for role in ["pm", "owner", "developer"] {
            assert_eq!(writer(Some(role)), Ok(()));
        }
        for role in [Some("coder"), Some("reviewer"), Some(""), None] {
            let err = writer(role).unwrap_err();
            assert_eq!(err.code(), "status_writer_not_allowed", "{role:?}");
        }
    }

    #[test]
    fn an_override_needs_a_reason_and_no_override_takes_the_computed_health() {
        let computed = Some(Health::OnTrack);
        assert_eq!(health(None, None, computed), Ok((computed, None)));
        assert_eq!(
            health(computed, Some("same"), computed),
            Ok((computed, None))
        );
        assert_eq!(
            health(Some(Health::AtRisk), Some(" "), computed)
                .unwrap_err()
                .code(),
            "health_override_needs_reason"
        );
        assert_eq!(
            health(Some(Health::AtRisk), Some("Outage"), None),
            Ok((Some(Health::AtRisk), Some("Outage".to_owned())))
        );
    }

    #[test]
    fn a_pull_request_is_an_https_url_labelled_by_its_number() {
        assert_eq!(
            pr_label("https://github.com/o/r/pull/160").as_deref(),
            Some("#160")
        );
        assert_eq!(
            pr_label("https://example.com/x").as_deref(),
            Some("https://example.com/x")
        );
        assert_eq!(pr_label("http://github.com/o/r/pull/1"), None);
        assert_eq!(pr_label("https://"), None);
        assert_eq!(pr_label("https://a b"), None);
    }
}
