//! The training as people read it.

use super::{SkillGoal, SkillStanding, Training};

const MINUTE: u64 = 60;
const HOUR: u64 = 3600;

/// A time as an estimate: "about 17 min", "about 2 h 30 min".
pub fn time_in_words(seconds: u64) -> String
{
    if seconds < MINUTE
    {
        return "under a minute".to_string();
    }
    let minutes = seconds.div_ceil(MINUTE);
    if minutes < 100
    {
        return format!("about {minutes} min");
    }
    // Nobody trains to the minute for hours.
    let minutes = minutes.div_ceil(5).saturating_mul(5);
    let (hours, rest) = (minutes / (HOUR / MINUTE), minutes % (HOUR / MINUTE));
    return match rest
    {
        0 => format!("about {hours} h"),
        rest => format!("about {hours} h {rest} min"),
    };
}

/// A level without the decimals that some games keep.
pub(super) fn level_text(level: f64) -> String
{
    return format!("{:.0}", level.floor());
}

/// The same as a number.
pub(super) fn whole_level(level: f64) -> u64
{
    return level_text(level).parse().unwrap_or(0);
}

impl SkillStanding
{
    /// The level and what is left: "150 of 1000, about 17 min to the maximum".
    pub fn level_in_words(&self) -> String
    {
        let Some(level) = self.level else
        {
            return "the save does not hold it".to_string();
        };
        let rank = self.rank.as_ref().map_or_else(String::new, |rank| return format!(" ({rank})"));
        let left = match (self.is_done(), self.seconds_left)
        {
            (true, _) => "at the maximum".to_string(),
            (false, Some(seconds)) => format!("{} to the maximum", time_in_words(seconds)),
            (false, None) if self.has_unknown_pace() => "nobody knows how long to the maximum".to_string(),
            (false, None) => "no way to the maximum is open yet".to_string(),
        };
        return format!("{} of {}{rank}, {left}", level_text(level), level_text(self.max));
    }
}

impl SkillStanding
{
    /// There is a way to go on, but not how fast it is.
    pub fn has_unknown_pace(&self) -> bool
    {
        return self.now.as_ref().is_some_and(|now| return now.seconds.is_none());
    }
}

impl SkillGoal
{
    /// "250 for “Amphibious Assault”: about 2 min".
    pub fn in_words(&self) -> String
    {
        let time = self.seconds.map_or_else(String::new, |seconds| return format!(": {}", time_in_words(seconds)));
        let opens = self.opens.as_ref().map_or_else(String::new, |opens| return format!(", open {opens}"));
        return match self.needed_for.is_some()
        {
            true => format!("needs {} for “{}”{opens}{time}", level_text(self.level), self.name),
            false => format!("{} at {}{time}", self.name, level_text(self.level)),
        };
    }
}

impl Training
{
    /// Where it leads and how long that takes: "to 800, about 40 min".
    pub fn result_in_words(&self) -> String
    {
        let time = self.seconds.map_or_else(|| return "time not known".to_string(), time_in_words);
        return format!("to {}, {time}", level_text(self.up_to));
    }

    /// What to do and where, on one line.
    pub fn in_words(&self) -> String
    {
        let mut line = self.what.clone();
        if let Some(place) = &self.place
        {
            line.push_str(&format!(" ({place})"));
        }
        if let Some(amount) = &self.amount
        {
            line.push_str(&format!(", {amount}"));
        }
        if !self.opens_after.is_empty()
        {
            line.push_str(&format!(", after “{}”", self.opens_after.join("”, “")));
        }
        return line;
    }
}
