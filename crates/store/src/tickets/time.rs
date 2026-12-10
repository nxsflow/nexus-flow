//! A ticket's times (RFC 0002, "The ticket", "Notes"): a ticket's `createdAt` and `updatedAt` are
//! RFC 3339 instants in UTC to the second, and a note's `createdAt` one to the microsecond, which
//! `nxs` writes; `due` and `deferUntil` are RFC 3339 times the writer gives, a full date or a date
//! and time with its offset, stored as written, and compared with now in seconds after the
//! epoch.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::decisions::date::{civil, is_date};

/// Now, as an RFC 3339 instant in UTC to the second, such as `2026-11-28T09:00:00Z`.
pub fn now() -> String {
    instant(elapsed().as_secs(), None)
}

/// Now, as an RFC 3339 instant in UTC to the microsecond, such as
/// `2026-11-28T09:00:00.000250Z`: a note's `createdAt`, whose six digits keep the notes of one
/// second in the order they were written when `byTicket` sorts them as text.
pub fn now_micros() -> String {
    let elapsed = elapsed();
    instant(elapsed.as_secs(), Some(elapsed.subsec_micros()))
}

/// Now as one instant, both to the second, as a ticket's `updatedAt`, and to the microsecond, as a
/// note's `createdAt`, for a change that writes both.
pub fn now_and_micros() -> (String, String) {
    let elapsed = elapsed();
    let seconds = elapsed.as_secs();
    (
        instant(seconds, None),
        instant(seconds, Some(elapsed.subsec_micros())),
    )
}

/// Now, as seconds after the epoch.
pub(crate) fn now_seconds() -> i64 {
    i64::try_from(elapsed().as_secs()).unwrap_or(i64::MAX)
}

/// The time `text`, an RFC 3339 `full-date` or `date-time` as [`is_time`] takes it, as whole
/// seconds after the epoch, its fraction dropped; a date alone is its first second in UTC. `None`
/// when `text` is no time.
pub(crate) fn seconds(text: &str) -> Option<i64> {
    if !is_time(text) {
        return None;
    }
    let number = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let days = days(number(0..4)?, number(5..7)?, number(8..10)?);
    if text.len() == 10 {
        return Some(days * 86_400);
    }
    let clock = number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    let zone = text[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone.split_at_checked(1) {
        Some(("+", hm)) => offset_of(hm)?,
        Some(("-", hm)) => -offset_of(hm)?,
        _ => 0,
    };
    Some(days * 86_400 + clock - offset)
}

/// The instant `seconds` after the epoch, RFC 3339 in UTC to the second.
pub(crate) fn at(seconds: i64) -> String {
    instant(u64::try_from(seconds).unwrap_or(0), None)
}

/// `HH:MM` as seconds.
fn offset_of(hm: &str) -> Option<i64> {
    Some(hm.get(0..2)?.parse::<i64>().ok()? * 3600 + hm.get(3..5)?.parse::<i64>().ok()? * 60)
}

/// The days from 1970-01-01 to the date `year`-`month`-`day`, by Howard Hinnant's
/// `days_from_civil`, the inverse of [`civil`].
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn elapsed() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// The instant `seconds` after the epoch, with `micros` as six digits after the second.
fn instant(seconds: u64, micros: Option<u32>) -> String {
    let (year, month, day) = civil(i64::try_from(seconds / 86_400).unwrap_or(0));
    let second = seconds % 86_400;
    let fraction = micros.map(|m| format!(".{m:06}")).unwrap_or_default();
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{fraction}Z",
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

/// Whether `text` is an RFC 3339 `full-date`, such as `2026-12-01`, or `date-time`, such as
/// `2026-12-01T09:00:00Z` or `2026-12-01T09:00:00.5+01:00`.
pub fn is_time(text: &str) -> bool {
    if text.len() <= 10 {
        return is_date(text);
    }
    let (date, rest) = text.split_at(10);
    let Some(rest) = rest.strip_prefix(['T', 't']) else {
        return false;
    };
    is_date(date) && is_time_of_day(rest)
}

/// `HH:MM:SS`, an optional fraction, and `Z` or `±HH:MM`.
fn is_time_of_day(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() < 9 || !clock(&b[..8], 23, 60) {
        return false;
    }
    let mut rest = &b[8..];
    if let Some(fraction) = rest.strip_prefix(b".") {
        let digits = fraction.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        rest = &fraction[digits..];
    }
    match rest {
        [b'Z' | b'z'] => true,
        [b'+' | b'-', offset @ ..] => offset.len() == 5 && clock(offset, 23, 59),
        _ => false,
    }
}

/// `HH:MM` or `HH:MM:SS`, with hours up to `hours` and the last part up to `last`; a leap second
/// is `60`.
fn clock(b: &[u8], hours: u8, last: u8) -> bool {
    let two = |i: usize| -> Option<u8> {
        let pair = b.get(i..i + 2)?;
        pair.iter()
            .all(u8::is_ascii_digit)
            .then(|| (pair[0] - b'0') * 10 + (pair[1] - b'0'))
    };
    let ok = |i, max| two(i).is_some_and(|n| n <= max);
    match b.len() {
        5 => b[2] == b':' && ok(0, hours) && ok(3, last),
        8 => b[2] == b':' && b[5] == b':' && ok(0, hours) && ok(3, 59) && ok(6, last),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_3339_dates_and_times_are_times() {
        for text in [
            "2026-12-01",
            "2026-12-01T09:00:00Z",
            "2026-12-01t09:00:00z",
            "2026-12-01T09:00:00.25+01:00",
            "2026-12-31T23:59:60-05:30",
        ] {
            assert!(is_time(text), "{text}");
        }
        for text in [
            "",
            "2026-02-30",
            "2026-12-01 09:00:00Z",
            "2026-12-01T09:00:00",
            "2026-12-01T24:00:00Z",
            "2026-12-01T09:00Z",
            "2026-12-01T09:00:00.Z",
            "2026-12-01T09:00:00+1:00",
            "tomorrow",
        ] {
            assert!(!is_time(text), "{text}");
        }
    }

    #[test]
    fn a_time_is_its_seconds_after_the_epoch_with_its_offset_applied() {
        assert_eq!(seconds("1970-01-01"), Some(0));
        assert_eq!(seconds("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(
            seconds("2026-12-01T10:00:00+01:00"),
            seconds("2026-12-01T09:00:00Z")
        );
        assert_eq!(
            seconds("2026-12-01T03:30:00.75-05:30"),
            seconds("2026-12-01T09:00:00z")
        );
        assert_eq!(seconds("2026-12-01"), Some(1_796_083_200));
        assert_eq!(seconds("tomorrow"), None);
    }

    #[test]
    fn now_is_an_instant_to_the_second() {
        let now = now();
        assert_eq!(now.len(), 20, "{now}");
        assert!(is_time(&now), "{now}");
    }
}
