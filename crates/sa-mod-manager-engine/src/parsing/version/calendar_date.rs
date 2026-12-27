//! Calendar versions: the year range and whether parsed parts read as a date written with the year last.


/// A calendar version starts at this year and names three components.
pub(super) const MIN_CALENDAR_YEAR: u64 = 2000;

pub(super) const CALVER_COMPONENTS: usize = 3;

pub(super) const LAST_CALENDAR_YEAR: u64 = 2099;

pub(super) const MONTHS_IN_YEAR: u64 = 12;

pub(super) const MAX_DAY_OF_MONTH: u64 = 31;

/// Whether parsed version parts read as a date written with the year last: a
/// day and a month in either order (`30.09.2023`, `09.30.2023`) or a month
/// alone (`12.2023`).
pub(super) fn is_date_not_year_first(parts: &[u64]) -> bool
{
    let Some((year, before_year)) = parts.split_last() else
    {
        return false;
    };
    if !(MIN_CALENDAR_YEAR..=LAST_CALENDAR_YEAR).contains(year)
    {
        return false;
    }
    let is_month = |value: &u64| (1..=MONTHS_IN_YEAR).contains(value);
    let is_day = |value: &u64| (1..=MAX_DAY_OF_MONTH).contains(value);
    return match before_year
    {
        [month] => is_month(month),
        [first, second] => is_day(first) && is_day(second) && (is_month(first) || is_month(second)),
        _ => false,
    };
}
