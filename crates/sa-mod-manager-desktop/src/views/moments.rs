//! How long ago something was and how long it took, in words.

use crate::prelude::local_datetime;
use std::time::{SystemTime, UNIX_EPOCH};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

/// `3 days ago`, for a time in seconds since 1970. The exact time belongs in a
/// hint beside it.
pub(super) fn ago(unix: u64) -> String
{
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| return time.as_secs());
    return between(unix, now);
}

/// `3 days ago, 24 Dec 2026, 00:38`: the exact time as well, once several things
/// of a list can have the same age.
pub(super) fn when(unix: u64) -> String
{
    let age = ago(unix);
    let is_coarse = unix != 0 && !age.ends_with("minutes ago") && !age.ends_with("minute ago") && age != "just now";
    return if is_coarse { format!("{age}, {}", local_datetime(unix)) } else { age };
}

fn between(then: u64, now: u64) -> String
{
    if then == 0
    {
        return "at an unknown time".to_string();
    }
    let passed = now.saturating_sub(then);
    let units = [(YEAR, "year"), (MONTH, "month"), (DAY, "day"), (HOUR, "hour"), (MINUTE, "minute")];
    for (length, name) in units
    {
        let count = passed.checked_div(length).unwrap_or(0);
        if count > 0
        {
            return format!("{count} {name}{} ago", if count == 1 { "" } else { "s" });
        }
    }
    return "just now".to_string();
}

/// The day of a moment: `26 Dec 2026`.
pub(super) fn day_of(unix: u64) -> String
{
    return local_datetime(unix).split(',').next().unwrap_or_default().to_string();
}

/// `42s`, `58 min` or `1 h 5 min`, for a length in seconds.
pub(crate) fn lasting(seconds: u64) -> String
{
    let part = |length: u64, unit: u64| return length.checked_div(unit).unwrap_or(0);
    let hours = part(seconds, HOUR);
    let minutes = part(seconds.saturating_sub(hours.saturating_mul(HOUR)), MINUTE);
    return match (hours, minutes)
    {
        (0, 0) => format!("{seconds}s"),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_length_is_told_in_the_units_a_person_would_use()
    {
        assert_eq!(lasting(0), "0s");
        assert_eq!(lasting(42), "42s");
        assert_eq!(lasting(3529), "58 min");
        assert_eq!(lasting(HOUR * 2), "2 h");
        assert_eq!(lasting(HOUR + MINUTE * 5 + 30), "1 h 5 min");
    }

    #[test]
    fn the_largest_unit_that_fits_is_told()
    {
        let now = 1_800_000_000;
        let told = |passed: u64| return between(now - passed, now);
        assert_eq!(told(20), "just now");
        assert_eq!(told(MINUTE), "1 minute ago");
        assert_eq!(told(HOUR * 5), "5 hours ago");
        assert_eq!(told(DAY * 29), "29 days ago");
        assert_eq!(told(DAY * 70), "2 months ago");
        assert_eq!(told(YEAR * 2), "2 years ago");
        assert_eq!(between(0, now), "at an unknown time");
        assert_eq!(between(now + 50, now), "just now", "a clock that was set back");
    }
}
