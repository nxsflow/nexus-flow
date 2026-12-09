//! Relative time (NXS-330): "just now", "12 min ago", "2 h ago", "yesterday", "3 days ago", and
//! from a week on the date; and local time to the minute (NXS-367), "2026-12-07 15:15". A time is
//! an RFC 3339 date or instant, as the records hold it.

use chrono::{DateTime, FixedOffset, Local};

use super::Style;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

impl Style {
    /// `at` told relative to [`Style::now`]: under a minute "just now", then minutes, hours,
    /// "yesterday", days, and from a week on, or for a time to come, its date. What is no time
    /// is returned as it is.
    pub fn ago(&self, at: &str) -> String {
        let Some(then) = seconds(at) else {
            return at.to_owned();
        };
        let elapsed = self.now - then;
        match elapsed {
            e if !(0..7 * DAY).contains(&e) => at[..10].to_owned(),
            e if e < MINUTE => "just now".to_owned(),
            e if e < HOUR => format!("{} min ago", e / MINUTE),
            e if e < DAY => format!("{} h ago", e / HOUR),
            e if e < 2 * DAY => "yesterday".to_owned(),
            e => format!("{} days ago", e / DAY),
        }
    }
}

/// The zone a screen tells a time in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The system's local zone, as chrono reads it: `TZ` when set, else the system's zone.
    Local,
    /// A fixed offset in seconds east of UTC, so a test names the zone.
    #[cfg_attr(not(test), allow(dead_code))]
    Fixed(i32),
}

impl Style {
    /// The instant `at` in the local zone, to the minute: `2026-12-07 15:15`. What is no RFC
    /// 3339 instant is returned as it is.
    pub fn local(&self, at: &str) -> String {
        self.local_in(at, Zone::Local)
    }

    /// [`Style::local`] in `zone`.
    pub fn local_in(&self, at: &str, zone: Zone) -> String {
        const MINUTE: &str = "%Y-%m-%d %H:%M";
        let Ok(instant) = DateTime::parse_from_rfc3339(at) else {
            return at.to_owned();
        };
        match zone {
            Zone::Local => instant.with_timezone(&Local).format(MINUTE).to_string(),
            Zone::Fixed(east) => match FixedOffset::east_opt(east) {
                Some(zone) => instant.with_timezone(&zone).format(MINUTE).to_string(),
                None => at.to_owned(),
            },
        }
    }
}

/// `text`, an RFC 3339 `full-date` or `date-time`, as whole seconds after the epoch, its fraction
/// dropped; a date alone is its first second in UTC. `None` when `text` is no such time.
fn seconds(text: &str) -> Option<i64> {
    let digits = |from: usize, to: usize| -> Option<i64> {
        let part = text.get(from..to)?;
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let sep = |at: usize, c: u8| text.as_bytes().get(at) == Some(&c);
    if !(sep(4, b'-') && sep(7, b'-')) {
        return None;
    }
    let (year, month, day) = (digits(0, 4)?, digits(5, 7)?, digits(8, 10)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let date = days(year, month, day) * DAY;
    if text.len() == 10 {
        return Some(date);
    }
    if !(matches!(text.as_bytes().get(10), Some(b'T' | b't' | b' '))
        && sep(13, b':')
        && sep(16, b':'))
    {
        return None;
    }
    let clock = digits(11, 13)? * HOUR + digits(14, 16)? * MINUTE + digits(17, 19)?;
    let zone = text[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone.as_bytes().first() {
        Some(b'Z' | b'z') if zone.len() == 1 => 0,
        Some(&sign @ (b'+' | b'-')) if zone.len() == 6 && zone.as_bytes()[3] == b':' => {
            let minutes =
                zone[1..3].parse::<i64>().ok()? * HOUR + zone[4..6].parse::<i64>().ok()? * MINUTE;
            if sign == b'+' {
                minutes
            } else {
                -minutes
            }
        }
        _ => return None,
    };
    Some(date + clock - offset)
}

/// The days from 1970-01-01 to the civil date `year`-`month`-`day` (Howard Hinnant's
/// `days_from_civil`).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
