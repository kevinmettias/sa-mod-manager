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
pub(crate) fn ago(unix: u64) -> String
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

/// The day of a moment as it is spoken of: `Today`, `Yesterday`, `24 Dec`, or with its
/// year for one of another year.
pub(super) fn day_named(unix: u64) -> String
{
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| return time.as_secs());
    return day_seen_from(unix, now);
}

/// A time in the middle of the day before this one. A day on which the clock is changed
/// has an hour less or more, so the same time a day earlier can be of another day.
pub(super) fn day_before(unix: u64) -> u64
{
    const HOUR: u64 = 60 * 60;
    let hour = time_of(unix).and_then(|time| return time.split(':').next()?.parse::<u64>().ok()).unwrap_or(0);
    return unix.saturating_sub(DAY / 2).saturating_sub(hour.saturating_mul(HOUR));
}

fn day_seen_from(unix: u64, now: u64) -> String
{
    let (day, today) = (day_of(unix), day_of(now));
    return match day.rsplit_once(' ')
    {
        _ if unix == 0 => "At an unknown time".to_string(),
        _ if day == today => "Today".to_string(),
        _ if day == day_of(day_before(now)) => "Yesterday".to_string(),
        Some((short, year)) if today.ends_with(year) => short.to_string(),
        _ => day,
    };
}

/// The time of a moment on its day: `17:56`.
pub(super) fn time_of(unix: u64) -> Option<String>
{
    return local_datetime(unix).split_once(", ").filter(|_| return unix != 0).map(|(_, time)| return time.to_string());
}

/// A moment by its day and its time: `Today, 17:56`.
pub(super) fn moment_named(unix: u64) -> String
{
    return match time_of(unix)
    {
        Some(time) => format!("{}, {time}", day_named(unix)),
        None => day_named(unix),
    };
}

/// The days along the axis of a chart. A year is told only where it is another
/// than that of the day before it, and at the start than that of today.
pub(super) struct AxisDays
{
    year: String,
}

impl AxisDays
{
    pub(super) fn from_today() -> Self
    {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| return time.as_secs());
        return Self::after(&day_of(now));
    }

    fn after(day: &str) -> Self
    {
        return Self { year: year_of(day).to_string() };
    }

    /// `26 Dec`, for a `day` such as `26 Dec 2026`.
    pub(super) fn label(&self, day: &str) -> String
    {
        let year = year_of(day);
        return if year == self.year { day.trim_end_matches(year).trim_end().to_string() } else { day.to_string() };
    }

    /// The label of this day is on the axis.
    pub(super) fn wrote(&mut self, day: &str)
    {
        self.year = year_of(day).to_string();
    }
}

fn year_of(day: &str) -> &str
{
    return day.rsplit(' ').next().unwrap_or_default();
}

/// `42 s`, `58 min` or `1 h 5 min`, for a length in seconds.
pub(crate) fn lasting(seconds: u64) -> String
{
    let part = |length: u64, unit: u64| return length.checked_div(unit).unwrap_or(0);
    let hours = part(seconds, HOUR);
    let minutes = part(seconds.saturating_sub(hours.saturating_mul(HOUR)), MINUTE);
    return match (hours, minutes)
    {
        (0, 0) => format!("{seconds} s"),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    };
}

/// `29 Dec 2026, 01:37`, and `29 Dec 2026, 01:37:52` where that is not enough.
pub(super) fn moment(unix: u64, with_seconds: bool) -> String
{
    let written = local_datetime(unix);
    // No time zone is some seconds off from another.
    return if with_seconds { format!("{written}:{:02}", unix % 60) } else { written };
}

/// Whether two of these moments are told alike.
pub(super) fn has_twin(unix: u64, all: &[u64]) -> bool
{
    let written = local_datetime(unix);
    return all.iter().filter(|other| return local_datetime(**other) == written).count() > 1;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn two_saves_of_one_minute_are_told_apart_by_their_seconds()
    {
        let all = [1_798_536_050, 1_798_536_052, 1_798_530_000];
        assert_eq!(all.map(|unix| return has_twin(unix, &all)), [true, true, false]);
        let [first, second, alone] = all.map(|unix| return moment(unix, has_twin(unix, &all)));
        assert!(first.ends_with(":50") && second.ends_with(":52") && alone == local_datetime(1_798_530_000), "{first} {second} {alone}");
    }

    #[test]
    fn a_day_is_named_from_where_it_is_seen()
    {
        // The middle of a day everywhere, some time in 2026.
        let now = 1_790_000_000 / DAY * DAY + 12 * HOUR;
        assert_eq!(day_seen_from(now, now), "Today");
        assert_eq!(day_seen_from(now - DAY, now), "Yesterday");
        let this_year = day_seen_from(now - 9 * DAY, now);
        assert!(!this_year.contains("20") && day_of(now - 9 * DAY).starts_with(&this_year), "{this_year}");
        assert_eq!(day_seen_from(now - 2 * YEAR, now), day_of(now - 2 * YEAR), "another year is told");
        assert_eq!(day_seen_from(0, now), "At an unknown time");
    }

    #[test]
    fn the_day_before_is_the_day_before_all_year()
    {
        let new_year = 1_767_225_600;
        for now in (new_year..new_year + YEAR).step_by(usize::try_from(HOUR * 5).expect("five hours"))
        {
            let days: std::collections::BTreeSet<String> = (day_before(now)..=now).step_by(usize::try_from(HOUR / 2).expect("half an hour")).map(day_of).collect();
            assert_eq!(days.len(), 2, "{} and {}", local_datetime(day_before(now)), local_datetime(now));
        }
    }

    #[test]
    fn a_length_is_told_in_the_units_a_person_would_use()
    {
        assert_eq!(lasting(0), "0 s");
        assert_eq!(lasting(42), "42 s");
        assert_eq!(lasting(3529), "58 min");
        assert_eq!(lasting(HOUR * 2), "2 h");
        assert_eq!(lasting(HOUR + MINUTE * 5 + 30), "1 h 5 min");
    }

    #[test]
    fn the_days_of_a_chart_name_a_year_only_where_it_changes()
    {
        let mut days = AxisDays::after("3 Feb 2027");
        let mut told = Vec::new();
        for day in ["30 Dec 2026", "31 Dec 2026", "2 Jan 2027", "3 Feb 2027"]
        {
            told.push(days.label(day));
            days.wrote(day);
        }
        assert_eq!(told, ["30 Dec 2026", "31 Dec", "2 Jan 2027", "3 Feb"]);
        assert_eq!(AxisDays::after("3 Feb 2027").label("1 Feb 2027"), "1 Feb");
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
