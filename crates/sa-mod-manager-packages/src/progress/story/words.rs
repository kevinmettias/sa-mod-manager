//! The standing of an item in words, as the checklist, the map and the command
//! line show it.

use super::super::prices::Price;
use super::super::steps::ItemSteps;
use super::standing::{Availability, Ending, ItemStanding, MissedBy, Waiting};

/// One row of a table that says when something can be done.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WhenRow
{
    pub label: &'static str,
    /// What it is about, such as the missions that open an item.
    pub names: Vec<String>,
    /// How far off that is, or what else there is to say.
    pub more: Option<String>,
}

/// How soon an ending comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency
{
    /// The next thing that is done may be it.
    Next,
    /// Only a few things come before it.
    Near,
    Far,
}

/// An ending with this much or less before it is near.
const NEAR: usize = 3;

impl Ending
{
    /// Whether the item can be done again later.
    pub fn is_pause(&self) -> bool
    {
        return !self.again_after.is_empty();
    }

    /// What ends it for good, now or after it has been open again.
    pub fn for_good(&self) -> Option<&Ending>
    {
        return if self.is_pause() { self.then.as_ref()?.for_good() } else { Some(self) };
    }

    /// Whether it is a pause so soon that it is told before the loss behind it. One
    /// that is far off is no reason to hurry.
    fn is_near_pause(&self) -> bool
    {
        return self.is_pause() && self.urgency() < Urgency::Far;
    }

    /// What may never happen is not counted as near.
    pub fn urgency(&self) -> Urgency
    {
        return match self.away
        {
            _ if self.at_any_time => Urgency::Far,
            0 => Urgency::Next,
            1..=NEAR => Urgency::Near,
            _ => Urgency::Far,
        };
    }

    /// What ends it and how far off that is: `“The Green Sabre”, 3 missions away`.
    pub fn in_words(&self) -> String
    {
        let away = match (&self.decided_in, self.away)
        {
            (Some(mission), 0) => format!("decided in “{mission}”, which can be played now"),
            (Some(mission), _) => format!("decided in “{mission}”, {}", distance(self.away, self.missions)),
            (None, _) if self.at_any_time => "which can happen at any time".to_string(),
            (None, 0) => "which can be done now".to_string(),
            (None, _) => distance(self.away, self.missions),
        };
        return format!("“{}”, {away}", self.name);
    }

    /// What ends it, how far off that is, and when it can be done again, as rows.
    fn rows(&self) -> Vec<WhenRow>
    {
        let more = match (&self.decided_in, self.away)
        {
            (Some(mission), 0) => Some(format!("decided in “{mission}”, which can be played now")),
            (Some(mission), _) => Some(format!("decided in “{mission}”, {}", distance(self.away, self.missions))),
            (None, _) if self.at_any_time => Some("can happen at any time".to_string()),
            (None, 0) => Some("can be done now".to_string()),
            (None, _) => Some(distance(self.away, self.missions)),
        };
        let label = if self.is_pause() { "Pauses with" } else { "Ends with" };
        let mut rows = vec![WhenRow { label, names: vec![self.name.clone()], more }];
        if self.is_pause()
        {
            rows.push(WhenRow { label: "Again after", names: self.again_after.clone(), more: None });
            rows.extend(self.for_good().map(|last| return WhenRow { label: "Ends with", names: vec![last.name.clone()], more: None }));
        }
        return rows;
    }

    /// The same for a pause, with what ends it again:
    /// `“The Green Sabre”, 3 missions away, until “Home Coming”`.
    pub fn pause_in_words(&self) -> String
    {
        return format!("{}, until {}", self.in_words(), quoted(&self.again_after));
    }
}

impl Waiting
{
    /// `“The Green Sabre”, 3 missions away`.
    pub fn in_words(&self) -> String
    {
        let away = if self.away > self.after.len() { format!(", {}", distance(self.away, self.missions)) } else { String::new() };
        return format!("{}{away}", quoted(&self.after));
    }

    /// How much is to be done until it opens, with what it waits for: `3 missions
    /// away`; nothing where only time has to pass.
    pub fn away_in_words(&self) -> Option<String>
    {
        return (self.away > 0).then(|| return distance(self.away, self.missions));
    }
}

impl ItemStanding
{
    /// A few words to stand beside the name; none for what can be done at any time.
    pub fn hint(&self) -> Option<String>
    {
        return match &self.availability
        {
            Availability::Now { ends: None } => match self.facts.training.as_slice()
            {
                [] => self.facts.price.as_ref().and_then(Price::missing_in_words).or_else(|| return self.opening_hour()),
                [one] => Some(format!("train {} first", one.name)),
                [first, rest @ ..] => Some(format!("train {} and {} more first", first.name, rest.len())),
            },
            Availability::Now { ends: Some(ending) } if ending.is_near_pause() => Some(format!("pauses with “{}”", ending.name)),
            Availability::Now { ends: Some(ending) } => ending.for_good().map(|last| return format!("until “{}”", last.name)),
            Availability::Unsaid => None,
            Availability::Later(waiting) => Some(match waiting.after.as_slice()
            {
                [] => waiting.from.as_ref().map_or_else(|| return "later".to_string(), |from| return format!("from {from}")),
                [one] => format!("after {}", quote(one)),
                [first, rest @ ..] => format!("after {} and {} more", quote(first), rest.len()),
            }),
            Availability::Missed { .. } => Some("missed".to_string()),
        };
    }

    /// The hint for a line with the room. After a pause that is near it also says
    /// what is lost behind it: `pauses with “The Bridge”, ends with “Bea is gone”`.
    pub fn hint_to_the_end(&self) -> Option<String>
    {
        let hint = self.hint()?;
        let last = match &self.availability
        {
            Availability::Now { ends: Some(ending) } if ending.is_near_pause() => ending.for_good(),
            _ => None,
        };
        return Some(last.map_or_else(|| return hint.clone(), |last| return format!("{hint}, ends with “{}”", last.name)));
    }

    /// What it costs, while it can still be bought: `$30,000`.
    pub fn cost(&self) -> Option<String>
    {
        let is_missed = matches!(self.availability, Availability::Missed { .. });
        return self.facts.price.as_ref().filter(|_| return !is_missed).map(Price::costs_in_words);
    }

    /// Whether it can be bought now with the money there is.
    pub fn is_affordable(&self) -> bool
    {
        let is_open = matches!(self.availability, Availability::Now { .. });
        return is_open && self.facts.price.as_ref().is_some_and(|price| return price.missing().is_none());
    }

    /// How far it is, for a line with little room: `12%`. Nothing once it is missed.
    pub fn so_far_in_brief(&self) -> Option<String>
    {
        let is_missed = matches!(self.availability, Availability::Missed { .. });
        return self.facts.steps.as_ref().filter(|_| return !is_missed)?.in_brief();
    }

    /// When it opens, for something that is closed at the hour at which the save goes on.
    fn opening_hour(&self) -> Option<String>
    {
        return self.closed_until().map(|hour| return format!("opens at {hour}"));
    }

    /// The hour of the day it waits for, when the save goes on outside of its hours.
    pub fn closed_until(&self) -> Option<String>
    {
        let hours = self.facts.hours.as_ref().filter(|hours| return hours.is_closed())?;
        return Some(hours.from.to_string());
    }

    /// Whether the story takes back what is done of it now.
    pub fn is_in_vain(&self) -> bool
    {
        return matches!(&self.availability, Availability::Now { ends: Some(ending) } if ending.takes_back);
    }

    /// Whether it is better to wait with it: what speaks against it now ends with something
    /// that is still to come.
    pub fn is_better_later(&self) -> bool
    {
        return self.facts.risk_passes;
    }

    /// Whether nothing has to be earned for it first: neither money nor a skill.
    pub fn is_within_reach(&self) -> bool
    {
        return self.facts.training.is_empty() && self.facts.price.as_ref().is_none_or(|price| return price.missing().is_none());
    }

    /// Whether there is more to tell than that it can be done now.
    pub fn says_more(&self) -> bool
    {
        return !self.facts.is_empty() || self.hint().is_some();
    }

    /// The package's advice on an item that can be done, now or later, on one line.
    pub fn advice(&self) -> Option<String>
    {
        return self.facts.in_words().filter(|_| return !matches!(self.availability, Availability::Missed { .. }));
    }

    /// The hint with the advice behind it, for a list that nobody can point at.
    pub fn hint_and_advice(&self) -> Option<String>
    {
        return match (self.hint().filter(|_| return !self.is_day_in_steps()), self.advice())
        {
            (Some(hint), Some(advice)) => Some(format!("{hint}. {advice}")),
            (hint, advice) => hint.or(advice),
        };
    }

    /// The whole of it, in sentences.
    pub fn in_words(&self) -> String
    {
        let when = self.when_in_words();
        return match self.facts.in_words()
        {
            None => when,
            Some(facts) if self.is_day_in_steps() => facts,
            Some(facts) => format!("{when} {facts}"),
        };
    }

    /// Whether all there is to say of when it opens is the day of its next step,
    /// which the facts tell with the number of the step.
    fn is_day_in_steps(&self) -> bool
    {
        let is_told = self.facts.steps.as_ref().and_then(ItemSteps::in_words).is_some();
        return is_told && matches!(&self.availability, Availability::Later(waiting) if waiting.after.is_empty() && waiting.ends.is_none());
    }

    /// When it can be done, as the rows of a table; none for what is always open.
    pub fn when_rows(&self) -> Vec<WhenRow>
    {
        return match &self.availability
        {
            Availability::Now { ends } => ends.as_ref().map(Ending::rows).unwrap_or_default(),
            Availability::Later(waiting) =>
            {
                let away = (waiting.away > waiting.after.len()).then(|| return distance(waiting.away, waiting.missions));
                let mut rows = match waiting.after.as_slice()
                {
                    [] if self.is_day_in_steps() => Vec::new(),
                    [] =>
                    {
                        let when = waiting.from.clone().unwrap_or_else(|| return "later".to_string());
                        vec![WhenRow { label: "Opens", names: Vec::new(), more: Some(when) }]
                    }
                    after => vec![WhenRow { label: "Opens after", names: after.to_vec(), more: away }],
                };
                match &waiting.ends
                {
                    Some(ending) if waiting.only_without => rows.push(WhenRow { label: "Never if", names: vec![ending.name.clone()], more: None }),
                    ends => rows.extend(ends.as_ref().map(|ending| return ending.rows()).unwrap_or_default()),
                }
                rows
            }
            Availability::Missed { by: MissedBy::Ended(name) } => vec![WhenRow { label: "Ended with", names: vec![name.clone()], more: None }],
            Availability::Missed { by: MissedBy::Lost(name) } if name.is_empty() => Vec::new(),
            Availability::Missed { by: MissedBy::Lost(name) } => vec![WhenRow { label: "Needs", names: vec![name.clone()], more: Some("which is missed".to_string()) }],
            Availability::Unsaid => vec![WhenRow { label: "Open now", names: Vec::new(), more: Some("the save does not say".to_string()) }],
        };
    }

    /// When it can be done, in a sentence, without the facts.
    pub fn when_in_words(&self) -> String
    {
        return match &self.availability
        {
            Availability::Now { ends: None } => "Can be done now.".to_string(),
            Availability::Now { ends: Some(ending) } if ending.is_pause() =>
            {
                let then = ending.for_good().map_or_else(String::new, |last| return format!(" until “{}”", last.name));
                format!("Can be done now until {}, and again after {}{then}.", ending.in_words(), quoted(&ending.again_after))
            }
            Availability::Now { ends: Some(ending) } => format!("Can be done now, but only until {}.", ending.in_words()),
            Availability::Later(waiting) =>
            {
                let ends = match &waiting.ends
                {
                    None => String::new(),
                    Some(ending) if ending.is_pause() =>
                    {
                        format!(", stops with “{}” and opens again after {}", ending.name, quoted(&ending.again_after))
                    }
                    Some(ending) if waiting.only_without => format!(", but never if “{}”", ending.name),
                    Some(ending) => format!(", and ends with “{}”", ending.name),
                };
                match &waiting.from
                {
                    _ if !waiting.after.is_empty() => format!("Opens after {}{ends}.", waiting.in_words()),
                    Some(from) => format!("Can be done from {from}{ends}."),
                    None => format!("Comes later{ends}."),
                }
            }
            Availability::Missed { by: MissedBy::Ended(name) } => format!("Can no longer be done: it ended with “{name}”."),
            Availability::Missed { by: MissedBy::Lost(name) } if name.is_empty() => "Can no longer be done.".to_string(),
            Availability::Missed { by: MissedBy::Lost(name) } => format!("Can no longer be done: it needs “{name}”, which is missed."),
            Availability::Unsaid => "The save does not say whether it can be done now.".to_string(),
        };
    }
}

/// How much comes before something, in words.
fn distance(away: usize, missions: usize) -> String
{
    let others = away.saturating_sub(missions);
    let missions = (missions > 0).then(|| return counted(missions, "mission", "missions"));
    let others = (others > 0).then(|| return counted(others, "other thing", "other things"));
    let parts: Vec<String> = missions.into_iter().chain(others).collect();
    return format!("{} away", parts.join(" and "));
}

fn counted(count: usize, one: &str, several: &str) -> String
{
    return if count == 1 { format!("1 {one}") } else { format!("{count} {several}") };
}

/// `“One”, “Two” and “Three”`.
pub(in crate::progress) fn quoted(names: &[String]) -> String
{
    return match names
    {
        [] => String::new(),
        [one] => quote(one),
        [first @ .., last] =>
        {
            let first: Vec<String> = first.iter().map(|name| return quote(name)).collect();
            format!("{} and {}", first.join(", "), quote(last))
        }
    };
}

/// A name in quotation marks; what is a phrase of several names has its own.
pub(super) fn quote(name: &str) -> String
{
    return if name.contains('“') { name.to_string() } else { format!("“{name}”") };
}
