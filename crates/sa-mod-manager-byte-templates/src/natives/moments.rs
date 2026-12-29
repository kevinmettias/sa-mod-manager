//! Dates and times, in the ways files keep them.

mod written;

pub(super) use self::written::WRITERS;

use super::Table;
use crate::machine::{Machine, Stop, Value};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const PATTERNS: Table = &[
    ("std::time::epoch", now),
    ("std::time::to_utc", same),
    ("std::time::to_local", same),
    ("std::time::format", format_time),
];

pub(super) const TEMPLATES: Table = &[
    ("TimeTToString", unix_to_text),
    ("Time64TToString", unix_to_text),
    ("FileTimeToString", file_time_to_text),
    ("OleTimeToString", ole_time_to_text),
    ("DosDateToString", dos_date_to_text),
    ("DosTimeToString", dos_time_to_text),
    ("GUIDToString", guid_to_text),
    ("GetCurrentDateTime", |machine, given| {
        let since = now(machine, given)?.whole().unwrap_or_default();
        let pattern = if given.is_empty() { "MM/dd/yyyy hh:mm:ss".to_string() } else { String::from_utf8_lossy(&machine.given_text(given, 0)?).into_owned() };
        return machine.made(Moment::of_unix(since).map_or_else(String::new, |moment| return moment.laid_out_by_letters(&pattern)));
    }),
];

const DAY: i128 = 86_400;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The first of January 1970 was a Thursday.
const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

/// A moment as people read it.
struct Moment
{
    year: i128,
    month: i128,
    day: i128,
    hour: i128,
    minute: i128,
    second: i128,
    weekday: &'static str,
}

impl Moment
{
    /// `seconds` after the beginning of 1970, where no file is further away than some
    /// hundred thousand years.
    fn of_unix(seconds: i128) -> Option<Self>
    {
        let seconds = Some(seconds).filter(|seconds| return seconds.unsigned_abs() < 1 << 43)?;
        let days = seconds.div_euclid(DAY);
        let rest = seconds.rem_euclid(DAY);
        // Counting from the first of March puts the leap day at the end of the year.
        let shifted = days.saturating_add(719_468);
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let leaps = (day_of_era / 1460).saturating_sub(day_of_era / 36_524).saturating_add(day_of_era / 146_096);
        let year_of_era = day_of_era.saturating_sub(leaps) / 365;
        let days_before = year_of_era.saturating_mul(365).saturating_add(year_of_era / 4).saturating_sub(year_of_era / 100);
        let day_of_year = day_of_era.saturating_sub(days_before);
        let month_from_march = day_of_year.saturating_mul(5).saturating_add(2) / 153;
        let before_month = month_from_march.saturating_mul(153).saturating_add(2) / 5;
        let month = if month_from_march < 10 { month_from_march.saturating_add(3) } else { month_from_march.saturating_sub(9) };
        let year = year_of_era.saturating_add(era.saturating_mul(400)).saturating_add(i128::from(month <= 2));
        let weekday = usize::try_from(days.rem_euclid(7)).ok().and_then(|index| return WEEKDAYS.get(index));
        return Some(Self {
            year,
            month,
            day: day_of_year.saturating_sub(before_month).saturating_add(1),
            hour: rest / 3600,
            minute: (rest / 60) % 60,
            second: rest % 60,
            weekday: weekday.unwrap_or(&""),
        });
    }

    fn date(&self) -> String
    {
        return format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
    }

    fn time(&self) -> String
    {
        return format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second);
    }

    /// What `strftime` of C makes of the few letters that are used for it.
    fn laid_out(&self, pattern: &str) -> String
    {
        let month = usize::try_from(self.month.saturating_sub(1)).ok().and_then(|index| return MONTHS.get(index)).unwrap_or(&"");
        let mut text = String::new();
        let mut characters = pattern.chars();
        while let Some(character) = characters.next()
        {
            if character != '%'
            {
                text.push(character);
                continue;
            }
            let part = match characters.next()
            {
                Some('Y') => format!("{:04}", self.year),
                Some('y') => format!("{:02}", self.year.rem_euclid(100)),
                Some('m') => format!("{:02}", self.month),
                Some('d') => format!("{:02}", self.day),
                Some('H') => format!("{:02}", self.hour),
                Some('M') => format!("{:02}", self.minute),
                Some('S') => format!("{:02}", self.second),
                Some('b' | 'B') => (*month).to_string(),
                Some('a' | 'A') => self.weekday.to_string(),
                Some('F') => self.date(),
                Some('T' | 'X') => self.time(),
                Some('D' | 'x') => format!("{:02}/{:02}/{:02}", self.month, self.day, self.year.rem_euclid(100)),
                Some('c') => format!("{} {month} {} {} {}", self.weekday, self.day, self.time(), self.year),
                Some('%') => "%".to_string(),
                _ => String::new(),
            };
            text.push_str(&part);
        }
        return text;
    }

    /// `yyyy-MM-dd hh:mm:ss`, as the 010 Editor is told it.
    fn laid_out_by_letters(&self, pattern: &str) -> String
    {
        let mut text = String::new();
        let mut rest = pattern;
        while let Some(letter) = rest.chars().next()
        {
            let after = rest.trim_start_matches(letter);
            let run = rest.strip_suffix(after).unwrap_or(rest);
            let part = match letter
            {
                'y' if run.len() > 2 => format!("{:04}", self.year),
                'y' => format!("{:02}", self.year.rem_euclid(100)),
                'M' => format!("{:02}", self.month),
                'd' => format!("{:02}", self.day),
                'h' | 'H' => format!("{:02}", self.hour),
                'm' => format!("{:02}", self.minute),
                's' => format!("{:02}", self.second),
                _ => run.to_string(),
            };
            text.push_str(&part);
            rest = after;
        }
        return text;
    }
}

pub(super) fn unix_time(seconds: i128) -> String
{
    return Moment::of_unix(seconds).map_or_else(|| return seconds.to_string(), |moment| return format!("{} {}", moment.date(), moment.time()));
}

/// Ten-millionths of a second since the beginning of 1601.
pub(super) fn file_time(ticks: i128) -> String
{
    return unix_time((ticks / 10_000_000).saturating_sub(11_644_473_600));
}

/// Days since the end of 1899.
pub(super) fn ole_time(days: f64) -> String
{
    #[expect(clippy::cast_possible_truncation, reason = "a time that far away is shown as a number anyway")]
    let seconds = ((days - 25_569.0) * 86_400.0).round() as i128;
    return unix_time(seconds);
}

fn bits(number: i128, from: u32, count: u32) -> i128
{
    let mask = 1_i128.checked_shl(count).unwrap_or_default().saturating_sub(1);
    return number.checked_shr(from).unwrap_or_default() & mask;
}

pub(super) fn dos_date(number: i128) -> String
{
    return format!("{:04}-{:02}-{:02}", bits(number, 9, 7).saturating_add(1980), bits(number, 5, 4), bits(number, 0, 5));
}

pub(super) fn dos_time(number: i128) -> String
{
    return format!("{:02}:{:02}:{:02}", bits(number, 11, 5), bits(number, 5, 6), bits(number, 0, 5).saturating_mul(2));
}

/// `{00112233-4455-6677-8899-AABBCCDDEEFF}`, whose first three numbers have an order of bytes.
pub(super) fn guid(bytes: &[u8], is_big: bool) -> String
{
    let joined = |from: usize, to: usize, is_turned: bool| {
        let own = bytes.get(from..to).unwrap_or_default();
        let shown = |byte: &u8| return format!("{byte:02X}");
        return if is_turned { own.iter().rev().map(shown).collect::<String>() } else { own.iter().map(shown).collect() };
    };
    let turned = !is_big;
    return format!("{{{}-{}-{}-{}-{}}}", joined(0, 4, turned), joined(4, 6, turned), joined(6, 8, turned), joined(8, 10, false), joined(10, 16, false));
}

fn now(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map(|since| return since.as_secs());
    return Ok(Value::of_length(since.unwrap_or_default()));
}

/// Times are kept as they are and only become dates when they are shown.
fn same(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return machine.given(given, 0);
}

fn format_time(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let seconds = machine.given_whole(given, 0)?;
    let pattern = if given.len() > 1 { machine.given_text(given, 1)? } else { b"%c".to_vec() };
    machine.pay_for(pattern.len().saturating_mul(16))?;
    let text = Moment::of_unix(seconds).map(|moment| return moment.laid_out(&String::from_utf8_lossy(&pattern)));
    return machine.made(text.unwrap_or_default());
}

fn unix_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    if let (Some(pattern), Some(moment)) = (given.get(1), Moment::of_unix(number))
    {
        let pattern = machine.shown_plainly(pattern);
        return machine.made(moment.laid_out_by_letters(&pattern));
    }
    return machine.made(unix_time(number));
}

fn file_time_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    return machine.made(file_time(number));
}

fn ole_time_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_real(given, 0)?;
    return machine.made(ole_time(number));
}

fn dos_date_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    return machine.made(dos_date(number));
}

fn dos_time_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    return machine.made(dos_time(number));
}

fn guid_to_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let bytes = given.first().map(|value| return machine.raw_bytes(value)).transpose()?;
    let is_big = machine.endian == sa_mod_manager_byte_editing::values::Endian::Big;
    return machine.made(guid(&bytes.unwrap_or_default(), is_big));
}
