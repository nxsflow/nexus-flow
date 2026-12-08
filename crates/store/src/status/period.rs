//! A draft's period and day (RFC 0007, "Writing a note"): `until` is now, in UTC; `since` is
//! the option given, or else the `until` of the newest note that no note corrects, or else 24
//! hours before `until`; `date` is the option given, or else the day `until` falls on in the
//! note's time zone.

use std::collections::BTreeSet;

use super::StatusError;
use crate::tickets::time::{at, seconds};

/// A day, in seconds.
const DAY: i64 = 86_400;

/// A note of the repository space as the period reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteUntil {
    /// Its object id.
    pub id: String,
    /// Its `until`, RFC 3339 in UTC.
    pub until: String,
    /// The object id of the note it corrects, if any.
    pub corrects: Option<String>,
}

/// The `until` of the newest note among `notes` that no note corrects: the latest `until`, as
/// text, since `nxs` writes them in UTC; `None` when there is none.
pub fn newest_until(notes: &[NoteUntil]) -> Option<String> {
    let corrected: BTreeSet<&str> = notes.iter().filter_map(|n| n.corrects.as_deref()).collect();
    notes
        .iter()
        .filter(|n| !corrected.contains(n.id.as_str()))
        .map(|n| n.until.clone())
        .max()
}

/// The period `since` to `until`, both RFC 3339 in UTC to the second: `until` is `now`; `since`
/// is `since` when given, else `newest`, else 24 hours before `until`. A `since` that is not
/// before `until` is refused.
pub fn period(
    since: Option<&str>,
    newest: Option<&str>,
    now: &str,
) -> Result<(String, String), StatusError> {
    let time = |field: &'static str, text: &str| {
        seconds(text).ok_or_else(|| StatusError::NotATime {
            field,
            text: text.to_owned(),
        })
    };
    let until = time("now", now)?;
    let since = match (since, newest.and_then(seconds)) {
        (Some(since), _) => time("since", since)?,
        (None, Some(newest)) => newest,
        (None, None) => until - DAY,
    };
    if since >= until {
        return Err(StatusError::SinceNotBeforeUntil {
            since: at(since),
            until: at(until),
        });
    }
    Ok((at(since), at(until)))
}

/// The machine's local IANA zone: `TZ`, else the zone `/etc/localtime` links to, else `UTC`.
pub fn local_zone() -> String {
    if let Some(zone) = std::env::var("TZ")
        .ok()
        .map(|tz| tz.trim_start_matches(':').to_owned())
        .filter(|tz| !tz.is_empty())
    {
        return zone;
    }
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|target| {
            let target = target.to_string_lossy().into_owned();
            target
                .split_once("zoneinfo/")
                .map(|(_, zone)| zone.to_owned())
        })
        .unwrap_or_else(|| "UTC".to_owned())
}

/// The day `until`, RFC 3339 in UTC, falls on in the IANA zone `zone`, by the bundled tzdb, `YYYY-MM-DD`; an unknown
/// zone is refused.
pub fn day_in(until: &str, zone: &str) -> Result<String, StatusError> {
    let zone = time_zone(zone)?;
    let seconds = seconds(until).ok_or_else(|| StatusError::NotATime {
        field: "until",
        text: until.to_owned(),
    })?;
    let instant = jiff::Timestamp::from_second(seconds).map_err(|_| StatusError::NotATime {
        field: "until",
        text: until.to_owned(),
    })?;
    Ok(zone.to_datetime(instant).date().to_string())
}

/// The IANA zone `name`, from the tzdb bundled into the binary, so the same name gives the same
/// zone on every machine; an unknown zone is refused.
pub fn time_zone(name: &str) -> Result<jiff::tz::TimeZone, StatusError> {
    jiff::tz::db()
        .get(name)
        .map_err(|_| StatusError::UnknownTimeZone {
            zone: name.to_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, until: &str, corrects: Option<&str>) -> NoteUntil {
        NoteUntil {
            id: id.to_owned(),
            until: until.to_owned(),
            corrects: corrects.map(str::to_owned),
        }
    }

    #[test]
    fn the_newest_note_is_the_latest_until_no_note_corrects() {
        let notes = [
            note("a", "2026-12-06T05:00:00Z", None),
            note("b", "2026-12-07T05:00:00Z", None),
            note("c", "2026-12-07T04:00:00Z", Some("b")),
        ];
        assert_eq!(
            newest_until(&notes).as_deref(),
            Some("2026-12-07T04:00:00Z")
        );
        assert_eq!(newest_until(&[]), None);
    }

    #[test]
    fn since_is_the_option_else_the_newest_note_else_a_day_before() {
        let now = "2026-12-08T06:00:00Z";
        assert_eq!(
            period(Some("2026-12-08T01:00:00+01:00"), Some("x"), now).unwrap(),
            ("2026-12-08T00:00:00Z".to_owned(), now.to_owned())
        );
        assert_eq!(
            period(None, Some("2026-12-07T05:00:00Z"), now).unwrap(),
            ("2026-12-07T05:00:00Z".to_owned(), now.to_owned())
        );
        assert_eq!(
            period(None, None, now).unwrap(),
            ("2026-12-07T06:00:00Z".to_owned(), now.to_owned())
        );
    }

    #[test]
    fn a_since_not_before_until_or_not_a_time_is_refused() {
        let now = "2026-12-08T06:00:00Z";
        assert_eq!(
            period(Some(now), None, now),
            Err(StatusError::SinceNotBeforeUntil {
                since: now.to_owned(),
                until: now.to_owned()
            })
        );
        assert_eq!(
            period(Some("yesterday"), None, now),
            Err(StatusError::NotATime {
                field: "since",
                text: "yesterday".to_owned()
            })
        );
    }

    #[test]
    fn the_day_is_counted_in_the_zone() {
        assert_eq!(day_in("2026-12-07T23:30:00Z", "UTC").unwrap(), "2026-12-07");
        assert_eq!(
            day_in("2026-12-07T23:30:00Z", "Etc/UTC").unwrap(),
            "2026-12-07"
        );
        assert_eq!(
            day_in("2026-12-07T23:30:00Z", "Europe/Berlin").unwrap(),
            "2026-12-08"
        );
        assert_eq!(
            day_in("2026-12-08T04:30:00Z", "America/Los_Angeles").unwrap(),
            "2026-12-07"
        );
        assert_eq!(
            day_in("2026-12-07T23:30:00Z", "Mars/Olympus"),
            Err(StatusError::UnknownTimeZone {
                zone: "Mars/Olympus".to_owned()
            })
        );
    }
}
