//! The hours of the day in which something can be started, and what the clock of the
//! save says to them.

use crate::prelude::*;
use super::super::save_fields::SaveFields;

const HOURS: u16 = 24;
const MINUTES: u16 = 60;

/// A time of the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeOfDay
{
    hour: u16,
    minute: u16,
}

impl TimeOfDay
{
    fn new(hour: u64, minute: u64) -> Option<Self>
    {
        let time = Self { hour: u16::try_from(hour).ok()?, minute: u16::try_from(minute).ok()? };
        return (time.hour < HOURS && time.minute < MINUTES).then_some(time);
    }

    /// "9:00", as a package writes it.
    fn parse(text: &str) -> Option<Self>
    {
        let (hour, minute) = text.split_once(':').filter(|(_, minute)| return minute.len() == 2)?;
        return Self::new(hour.parse().ok()?, minute.parse().ok()?);
    }
}

impl std::fmt::Display for TimeOfDay
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return write!(formatter, "{}:{:02}", self.hour, self.minute);
    }
}

impl Serialize for TimeOfDay
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error>
    {
        return serializer.collect_str(self);
    }
}

/// From when to when something can be started. It goes past midnight when it ends
/// earlier in the day than it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Hours
{
    pub from: TimeOfDay,
    pub to: TimeOfDay,
    /// Where the clock of the save stands, for what could be started otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_is_at: Option<TimeOfDay>,
}

impl Hours
{
    /// `["9:00", "17:00"]`
    pub(super) fn parse([from, to]: &[String; 2]) -> Option<Self>
    {
        let hours = Self { from: TimeOfDay::parse(from)?, to: TimeOfDay::parse(to)?, save_is_at: None };
        return (hours.from != hours.to).then_some(hours);
    }

    /// Whether the save stands at an hour at which it cannot be started.
    pub fn is_closed(&self) -> bool
    {
        return self.save_is_at.is_some_and(|now| {
            let (has_begun, is_over) = (now >= self.from, now >= self.to);
            return if self.from < self.to { !has_begun || is_over } else { !has_begun && is_over };
        });
    }

    /// "9:00 to 17:00"
    pub(super) fn span(&self) -> String
    {
        return format!("{} to {}", self.from, self.to);
    }

    pub(super) fn in_words(&self) -> String
    {
        let hours = self.span();
        return match self.save_is_at
        {
            Some(now) if self.is_closed() => format!("{hours}, but this save goes on at {now}"),
            Some(now) => format!("{hours}, and this save goes on at {now}"),
            None => hours,
        };
    }
}

/// `[clock]`: the fields of a save with the time of the day in the game.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clock
{
    hour: String,
    minute: String,
}

impl Clock
{
    /// Nothing for a save whose clock shows no time of a day.
    pub(super) fn in_save(&self, fields: &SaveFields<'_>) -> Option<TimeOfDay>
    {
        let part = |field: &str| return fields.value(field)?.as_u64();
        return TimeOfDay::new(part(&self.hour)?, part(&self.minute)?);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn hours(from: &str, to: &str, now: &str) -> Hours
    {
        let hours = Hours::parse(&[from.to_string(), to.to_string()]).expect("these are hours");
        return Hours { save_is_at: TimeOfDay::parse(now), ..hours };
    }

    #[test]
    fn something_is_closed_outside_its_hours_also_past_midnight()
    {
        let closed = |from: &str, to: &str, times: [&str; 4]| return times.map(|now| return hours(from, to, now).is_closed());
        assert_eq!(closed("9:00", "17:00", ["8:59", "9:00", "16:59", "17:00"]), [true, false, false, true]);
        assert_eq!(closed("20:00", "6:00", ["19:59", "20:00", "5:59", "6:00"]), [true, false, false, true]);
        assert!(!hours("9:00", "17:00", "").is_closed(), "a save that shows no time closes nothing");
    }

    #[test]
    fn the_save_s_own_time_is_told_beside_the_hours()
    {
        assert_eq!(hours("9:00", "17:00", "22:05").in_words(), "9:00 to 17:00, but this save goes on at 22:05");
        assert_eq!(hours("20:00", "6:00", "22:05").in_words(), "20:00 to 6:00, and this save goes on at 22:05");
        assert_eq!(hours("20:00", "6:00", "").in_words(), "20:00 to 6:00");
    }

    #[test]
    fn what_is_no_time_of_a_day_is_refused()
    {
        for [from, to] in [["9", "17:00"], ["9:00", "24:00"], ["9:0", "17:00"], ["9:00", "17:60"], ["9:00", "9:00"], ["-1:00", "9:00"]]
        {
            assert_eq!(Hours::parse(&[from.to_string(), to.to_string()]), None, "{from} to {to}");
        }
    }
}
