//! Unix timestamps as readable UTC datetimes, via Howard Hinnant's civil-from-days calendar.

mod local_time;

pub use local_time::{local_datetime, local_day, unix_of_local_stamp};

const SECONDS_PER_MINUTE: u64 = 60;

const SECONDS_PER_HOUR: u64 = 3600;

const SECONDS_PER_DAY: u64 = 86_400;

const CIVIL_EPOCH_OFFSET_DAYS: i64 = 719_468;

const DAYS_PER_ERA: i64 = 146_097;

const DAYS_BEFORE_ERA: i64 = 146_096;

const FOUR_YEAR_CORRECTION_DAYS: i64 = 1460;

const CENTURY_CORRECTION_DAYS: i64 = 36524;

const DAYS_PER_COMMON_YEAR: i64 = 365;

const YEARS_PER_ERA: i64 = 400;

const YEARS_PER_CENTURY: i64 = 100;

const LEAP_YEAR_DIVISOR: i64 = 4;

const MONTH_FORMULA_MULTIPLIER: i64 = 5;

const MONTH_FORMULA_OFFSET: i64 = 2;

const MONTH_FORMULA_DIVISOR: i64 = 153;

const MARCH_BASED_MONTH_COUNT: i64 = 10;

const JANUARY_FEBRUARY_SHIFT: i64 = 3;

const MARCH_BASED_YEAR_END_SHIFT: i64 = 9;

const FEBRUARY_MONTH: u32 = 2;

const MONTHS_PER_YEAR: i64 = 12;

/// Format a Unix timestamp (seconds) as a readable UTC datetime. Returns an
/// em dash for a zero/unknown timestamp.
pub fn human_datetime(unix_secs: u64) -> String
{
    if unix_secs == 0
    {
        return "—".to_string();
    }
    let days = (unix_secs / SECONDS_PER_DAY) as i64;
    let seconds_of_day = unix_secs % SECONDS_PER_DAY;
    let Some(date) = civil_from_days(days)
    else
    {
        return "—".to_string();
    };
    let year = date.year;
    let month = date.month;
    let day = date.day;
    let hour = seconds_of_day / SECONDS_PER_HOUR;
    let minute = (seconds_of_day % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second = seconds_of_day % SECONDS_PER_MINUTE;
    return format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC");
}

/// Howard Hinnant's civil-from-days: days since 1970-01-01 to (year, month, day).
struct CivilDate
{
    year: i64,
    month: u32,
    day: u32,
}

/// `None` only when the day count is too far out for the calendar arithmetic.
fn civil_from_days(days: i64) -> Option<CivilDate>
{
    let z = days.checked_add(CIVIL_EPOCH_OFFSET_DAYS)?;
    // Floor division and its remainder: the era and the day within it.
    let era = z.div_euclid(DAYS_PER_ERA);
    let day_of_era = z.rem_euclid(DAYS_PER_ERA); // [0, 146096]
    let year_of_era = day_of_era
        .checked_sub(day_of_era / FOUR_YEAR_CORRECTION_DAYS)?
        .checked_add(day_of_era / CENTURY_CORRECTION_DAYS)?
        .checked_sub(day_of_era / DAYS_BEFORE_ERA)?
        / DAYS_PER_COMMON_YEAR; // [0, 399]
    let year = era.checked_mul(YEARS_PER_ERA)?.checked_add(year_of_era)?;
    let days_before_year = DAYS_PER_COMMON_YEAR
        .checked_mul(year_of_era)?
        .checked_add(year_of_era / LEAP_YEAR_DIVISOR)?
        .checked_sub(year_of_era / YEARS_PER_CENTURY)?;
    let day_of_year = day_of_era.checked_sub(days_before_year)?; // [0, 365]
    let month_position = MONTH_FORMULA_MULTIPLIER
        .checked_mul(day_of_year)?
        .checked_add(MONTH_FORMULA_OFFSET)?
        / MONTH_FORMULA_DIVISOR; // [0, 11]
    let days_before_month = MONTH_FORMULA_DIVISOR
        .checked_mul(month_position)?
        .checked_add(MONTH_FORMULA_OFFSET)?
        / MONTH_FORMULA_MULTIPLIER;
    let day = day_of_year.checked_sub(days_before_month)?.checked_add(1)? as u32; // [1, 31]
    let month = if month_position < MARCH_BASED_MONTH_COUNT {
        month_position.checked_add(JANUARY_FEBRUARY_SHIFT)?
    } else {
        month_position.checked_sub(MARCH_BASED_YEAR_END_SHIFT)?
    } as u32; // [1, 12]
    let year = if month <= FEBRUARY_MONTH {
        year.checked_add(1)?
    } else {
        year
    };
    return Some(CivilDate { year, month, day });
}

/// The day count of [`civil_from_days`] for a date of the calendar.
fn days_from_civil(date: &CivilDate) -> Option<i64>
{
    let year = if date.month <= FEBRUARY_MONTH { date.year.checked_sub(1)? } else { date.year };
    let year_of_era = year.rem_euclid(YEARS_PER_ERA);
    let month_position = i64::from(date.month).checked_add(MARCH_BASED_YEAR_END_SHIFT)?.checked_rem(MONTHS_PER_YEAR)?;
    let days_before_month = MONTH_FORMULA_DIVISOR
        .checked_mul(month_position)?
        .checked_add(MONTH_FORMULA_OFFSET)?
        / MONTH_FORMULA_MULTIPLIER;
    let day_of_year = days_before_month.checked_add(i64::from(date.day))?.checked_sub(1)?;
    let day_of_era = DAYS_PER_COMMON_YEAR
        .checked_mul(year_of_era)?
        .checked_add(year_of_era / LEAP_YEAR_DIVISOR)?
        .checked_sub(year_of_era / YEARS_PER_CENTURY)?
        .checked_add(day_of_year)?;
    return year
        .div_euclid(YEARS_PER_ERA)
        .checked_mul(DAYS_PER_ERA)?
        .checked_add(day_of_era)?
        .checked_sub(CIVIL_EPOCH_OFFSET_DAYS);
}

/// The Unix time of a date in UTC as Windows and web services write it, such as
/// `2026-12-28T17:21:39.6495952Z`. Parts of a second are left off.
pub fn unix_of_utc(text: &str) -> Option<u64>
{
    let (day, time) = text.trim().split_once('T')?;
    let mut parts = day.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day)
    {
        return None;
    }
    let mut parts = time.trim_end_matches('Z').split(':');
    let hour: u64 = parts.next()?.parse().ok()?;
    let minute: u64 = parts.next()?.parse().ok()?;
    let second: u64 = parts.next()?.split('.').next()?.parse().ok()?;
    let days = u64::try_from(days_from_civil(&CivilDate { year, month, day })?).ok()?;
    return days
        .checked_mul(SECONDS_PER_DAY)?
        .checked_add(hour.checked_mul(SECONDS_PER_HOUR)?)?
        .checked_add(minute.checked_mul(SECONDS_PER_MINUTE)?)?
        .checked_add(second);
}

#[cfg(test)]
mod tests;
