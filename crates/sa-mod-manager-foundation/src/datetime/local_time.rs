//! Timestamps as a person reads them: in the time of this computer, with the
//! month as a word.

use super::{CivilDate, SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, civil_from_days};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A date and a time to the minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment
{
    year: i64,
    month: u32,
    day: u32,
    hour: u64,
    minute: u64,
}

impl Moment
{
    fn in_utc(unix_secs: u64) -> Option<Self>
    {
        let days = i64::try_from(unix_secs / SECONDS_PER_DAY).ok()?;
        let CivilDate { year, month, day } = civil_from_days(days)?;
        let second = unix_secs % SECONDS_PER_DAY;
        return Some(Self { year, month, day, hour: second / SECONDS_PER_HOUR, minute: second % SECONDS_PER_HOUR / SECONDS_PER_MINUTE });
    }

    /// `15 Dec 2026, 10:44`.
    fn in_words(self) -> String
    {
        let month = usize::try_from(self.month).ok().and_then(|month| return MONTHS.get(month.checked_sub(1)?)).copied().unwrap_or("?");
        return format!("{} {month} {}, {:02}:{:02}", self.day, self.year, self.hour, self.minute);
    }
}

/// `15 Dec 2026, 10:44` in the time zone of this computer, with the summer time
/// of that day. An em dash for a zero or unknown timestamp.
pub fn local_datetime(unix_secs: u64) -> String
{
    let moment = Moment::in_utc(unix_secs).filter(|_| return unix_secs != 0);
    return moment.map_or_else(|| return "—".to_string(), |moment| {
        return in_this_time_zone(moment).map_or_else(|| return format!("{} UTC", moment.in_words()), Moment::in_words);
    });
}

/// The day of a moment in the time zone of this computer: year, month and day.
pub fn local_day(unix_secs: u64) -> Option<(i64, u32, u32)>
{
    let moment = Moment::in_utc(unix_secs)?;
    let moment = in_this_time_zone(moment).unwrap_or(moment);
    return Some((moment.year, moment.month, moment.day));
}

/// `SYSTEMTIME` of the Windows API.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SystemTime
{
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    /// Without a time zone it takes the one that is set, and the summer time
    /// that held on that day.
    #[link_name = "SystemTimeToTzSpecificLocalTime"]
    fn to_local_time(zone: *const std::ffi::c_void, utc: *const SystemTime, local: *mut SystemTime) -> i32;
}

#[cfg(windows)]
fn in_this_time_zone(utc: Moment) -> Option<Moment>
{
    let utc = SystemTime {
        year: u16::try_from(utc.year).ok()?,
        month: u16::try_from(utc.month).ok()?,
        day: u16::try_from(utc.day).ok()?,
        hour: u16::try_from(utc.hour).ok()?,
        minute: u16::try_from(utc.minute).ok()?,
        ..SystemTime::default()
    };
    let mut local = SystemTime::default();
    // SAFETY: both pointers are to structures of this function that have the
    // layout the call reads and writes, and it keeps neither of them.
    let is_known = unsafe { to_local_time(std::ptr::null(), &raw const utc, &raw mut local) } != 0;
    return is_known.then(|| {
        return Moment {
            year: i64::from(local.year),
            month: u32::from(local.month),
            day: u32::from(local.day),
            hour: u64::from(local.hour),
            minute: u64::from(local.minute),
        };
    });
}

#[cfg(not(windows))]
fn in_this_time_zone(_utc: Moment) -> Option<Moment>
{
    return None;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// 14 November 2023, 22:13:20 in UTC.
    const SAMPLE: u64 = 1_700_000_000;

    #[test]
    fn a_moment_is_written_with_its_month_as_a_word()
    {
        let moment = Moment::in_utc(SAMPLE).expect("a date");
        assert_eq!(moment.in_words(), "14 Nov 2023, 22:13");
        assert_eq!(local_datetime(0), "—");
    }

    #[test]
    #[cfg(windows)]
    fn this_computers_time_is_less_than_a_day_from_utc()
    {
        let utc = Moment::in_utc(SAMPLE).expect("a date");
        let local = in_this_time_zone(utc).expect("a time zone is set");
        assert_eq!((local.year, local.month), (2023, 11));
        assert!(local.day.abs_diff(utc.day) <= 1, "{local:?}");
        assert_eq!(local_day(SAMPLE), Some((local.year, local.month, local.day)));
        assert_eq!(local.minute.abs_diff(utc.minute) % 15, 0, "zones differ by quarters of an hour");
    }
}
