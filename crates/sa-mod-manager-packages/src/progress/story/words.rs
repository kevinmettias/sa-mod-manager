//! The standing of an item in words, as the checklist, the map and the command
//! line show it.

use super::standing::{Availability, Ending, ItemStanding, MissedBy, Waiting};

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
}

impl ItemStanding
{
    /// A few words to stand beside the name; none for what can be done at any time.
    pub fn hint(&self) -> Option<String>
    {
        return match &self.availability
        {
            Availability::Now { ends: None } => None,
            Availability::Now { ends: Some(ending) } if !ending.is_pause() => Some(format!("until “{}”", ending.name)),
            // A pause that is far off is no reason to hurry.
            Availability::Now { ends: Some(ending) } => (ending.urgency() < Urgency::Far).then(|| return format!("pauses with “{}”", ending.name)),
            Availability::Unsaid => None,
            Availability::Later(waiting) => Some(match waiting.after.as_slice()
            {
                [] => "later".to_string(),
                [one] => format!("after {}", quote(one)),
                [first, rest @ ..] => format!("after {} and {} more", quote(first), rest.len()),
            }),
            Availability::Missed { .. } => Some("missed".to_string()),
        };
    }

    /// Whether there is more to tell than that it can be done now.
    pub fn says_more(&self) -> bool
    {
        return self.note.is_some() || self.hint().is_some();
    }

    /// The package's advice on an item that can be done, now or later.
    pub fn advice(&self) -> Option<&str>
    {
        return self.note.as_deref().filter(|_| return !matches!(self.availability, Availability::Missed { .. }));
    }

    /// The hint with the advice behind it, for a list that nobody can point at.
    pub fn hint_and_advice(&self) -> Option<String>
    {
        return match (self.hint(), self.advice())
        {
            (Some(hint), Some(advice)) => Some(format!("{hint}. {advice}")),
            (hint, advice) => hint.or_else(|| return advice.map(str::to_string)),
        };
    }

    /// The whole of it, in sentences.
    pub fn in_words(&self) -> String
    {
        let mut text = match &self.availability
        {
            Availability::Now { ends: None } => "Can be done now.".to_string(),
            Availability::Now { ends: Some(ending) } if ending.is_pause() =>
            {
                let then = ending.for_good().map_or_else(String::new, |last| return format!(" until “{}”", last.name));
                format!("Can be done now until {}, and again after {}{then}.", ending.in_words(), quoted(&ending.again_after))
            }
            Availability::Now { ends: Some(ending) } => format!("Can be done now, but only until {}.", ending.in_words()),
            Availability::Later(waiting) if waiting.after.is_empty() => "Comes later.".to_string(),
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
                format!("Opens after {}{ends}.", waiting.in_words())
            }
            Availability::Missed { by: MissedBy::Ended(name) } => format!("Can no longer be done: it ended with “{name}”."),
            Availability::Missed { by: MissedBy::Lost(name) } if name.is_empty() => "Can no longer be done.".to_string(),
            Availability::Missed { by: MissedBy::Lost(name) } => format!("Can no longer be done: it needs “{name}”, which is missed."),
            Availability::Unsaid => "The save does not say whether it can be done now.".to_string(),
        };
        if let Some(note) = &self.note
        {
            text.push(' ');
            text.push_str(note);
        }
        return text;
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
pub(super) fn quoted(names: &[String]) -> String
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
