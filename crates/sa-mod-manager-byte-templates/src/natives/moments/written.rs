//! Dates and times that somebody wrote, as the numbers that files keep.

use super::DAY;
use crate::machine::{Machine, Stop, Value};
use crate::natives::Table;

pub(in crate::natives) const WRITERS: Table = &[
    ("StringToFileTime", |machine, given| return store(machine, given, |moment| return Value::Whole(moment.seconds.saturating_add(11_644_473_600).saturating_mul(10_000_000)))),
    ("StringToTimeT", |machine, given| return store(machine, given, |moment| return Value::Whole(moment.seconds))),
    ("StringToTime64T", |machine, given| return store(machine, given, |moment| return Value::Whole(moment.seconds))),
    ("StringToOleTime", |machine, given| return store(machine, given, |moment| return Value::Real(days_of(moment.seconds)))),
    ("StringToDosDate", |machine, given| return store(machine, given, |moment| return Value::Whole(moment.dos_date()))),
    ("StringToDosTime", |machine, given| return store(machine, given, |moment| return Value::Whole(moment.dos_time()))),
];
/// How the 010 Editor writes a date unless it is told another way.
const USUAL: &[u8] = b"MM/dd/yyyy hh:mm:ss";

/// A moment as it was written, and how many seconds after the beginning of 1970 it is.
#[derive(Debug)]
struct Written
{
    parts: [i128; 6],
    seconds: i128,
}

impl Written
{
    fn dos_date(&self) -> i128
    {
        let [year, month, day, ..] = self.parts;
        return (year.saturating_sub(1980).clamp(0, 127) << 9) | (month << 5) | day;
    }

    fn dos_time(&self) -> i128
    {
        let [.., hour, minute, second] = self.parts;
        return (hour << 11) | (minute << 5) | (second / 2);
    }
}

fn days_of(seconds: i128) -> f64
{
    return Value::Whole(seconds).real().unwrap_or_default() / 86_400.0 + 25_569.0;
}

/// How many days after the first of January 1970 a day is. Years begin with March here, which
/// puts the leap day at their end.
fn days_since_1970(year: i128, month: i128, day: i128) -> i128
{
    let year = if month <= 2 { year.saturating_sub(1) } else { year };
    let month_from_march = if month > 2 { month.saturating_sub(3) } else { month.saturating_add(9) };
    let day_of_year = (month_from_march.saturating_mul(153).saturating_add(2) / 5).saturating_add(day).saturating_sub(1);
    let leaps = year.div_euclid(4).saturating_sub(year.div_euclid(100)).saturating_add(year.div_euclid(400));
    return year.saturating_mul(365).saturating_add(leaps).saturating_add(day_of_year).saturating_sub(719_468);
}

/// Reads `text` the way `pattern` lays it out. `None` when it is written in another way.
fn read(text: &[u8], pattern: &[u8]) -> Option<Written>
{
    // Without a year it is the first day that there is a number for.
    let mut parts = [1970, 1, 1, 0, 0, 0];
    let mut text = text.trim_ascii();
    let mut pattern = pattern;
    while let Some(letter) = pattern.first().copied()
    {
        let run = pattern.iter().take_while(|own| return **own == letter).count();
        pattern = pattern.get(run..)?;
        let index = match letter
        {
            b'y' => 0,
            b'M' => 1,
            b'd' => 2,
            b'h' | b'H' => 3,
            b'm' => 4,
            b's' => 5,
            _ => {
                // The time may be left out behind the date.
                if text.is_empty()
                {
                    break;
                }
                text = text.strip_prefix([letter].repeat(run).as_slice())?;
                continue;
            }
        };
        let count = text.iter().take(run.max(2)).take_while(|byte| return byte.is_ascii_digit()).count();
        let number: i128 = std::str::from_utf8(text.get(..count)?).ok()?.parse().ok()?;
        text = text.get(count..)?;
        // A year of two digits is one of the hundred that end with 2029.
        let number = if index == 0 && count <= 2 { number.saturating_add(if number < 30 { 2000 } else { 1900 }) } else { number };
        *parts.get_mut(index)? = number;
    }
    let [year, month, day, hour, minute, second] = parts;
    let is_known = (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60 && second < 61;
    let of_day = hour.saturating_mul(3600).saturating_add(minute.saturating_mul(60)).saturating_add(second);
    let seconds = days_since_1970(year, month, day).saturating_mul(DAY).saturating_add(of_day);
    return is_known.then_some(Written { parts, seconds });
}

/// `StringToFileTime(text, into, layout)`: 0, or -1 when the text is no such date.
fn store(machine: &mut Machine<'_>, given: &[Value], made: fn(&Written) -> Value) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let pattern = if given.len() > 2 { machine.given_text(given, 2)? } else { USUAL.to_vec() };
    machine.pay_for(text.len().saturating_add(pattern.len()))?;
    let (Some(written), Some(into)) = (read(&text, &pattern), given.get(1)) else
    {
        return Ok(Value::Whole(-1));
    };
    machine.store_given(into, made(&written))?;
    return Ok(Value::Whole(0));
}
