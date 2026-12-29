//! `story.toml`: when the items of a checklist can be done. A package names the
//! parts of its story, what each item opens after and what closes it for good;
//! [`standing`] says what that means for one save.

mod facts;
mod hours;
mod reading;
mod road;
mod schema;
mod standing;
#[cfg(test)]
mod tests;
mod words;

use crate::prelude::*;
use crate::save_layout::annotated::AnnotatedLayout;
use super::applies::AppliesWhen;
use super::save_fields::SaveFields;
use super::state::ItemState;
use self::facts::Risk;
use self::hours::Clock;

pub use self::facts::{FactKind, Facts, LowSkill};
pub use self::hours::{Hours, TimeOfDay};
pub use self::road::Milestone;
pub use self::schema::parse_story;
pub use self::standing::{Availability, Deadline, Ending, ItemStanding, MissedBy, PartStanding, PartState, StoryItem, StoryStanding, Waiting};
pub use self::words::{Urgency, WhenRow};
pub(super) use self::words::quoted;

/// The story of one package, with every reference resolved.
#[derive(Clone, Debug, Default)]
pub struct Story
{
    parts: Vec<StoryPart>,
    events: Vec<StoryEvent>,
    windows: Vec<Window>,
    /// The windows of each item, by its key, in the order they are declared.
    windows_of: BTreeMap<String, Vec<usize>>,
    own_texts: Vec<OwnText>,
    /// The part in which each item opens, by its key.
    opens_in: BTreeMap<String, usize>,
    people: People,
    characters: Characters,
    /// Where a save has the time of the day.
    clock: Option<Clock>,
}

/// Whom the player can be, and which items only some of them can do.
#[derive(Clone, Debug, Default)]
struct Characters
{
    /// In the order in which the package names them.
    names: Vec<String>,
    /// The places among the names of those who can do an item, by its key. An item
    /// that everyone can do is not here.
    who_can: BTreeMap<String, Vec<usize>>,
}

impl Characters
{
    /// Those who can do an item, when not all of them can; else none.
    fn who_can(&self, category: &str, item: &str) -> Vec<&str>
    {
        let places = self.who_can.get(&item_key(category, item)).map_or(&[][..], Vec::as_slice);
        return places.iter().filter_map(|place| return self.names.get(*place)).map(String::as_str).collect();
    }
}

/// Who gives the player which items.
#[derive(Clone, Debug, Default)]
struct People
{
    /// In the order in which the package names them.
    names: Vec<String>,
    /// The place among the names of the one who gives an item, by its key.
    giver_of: BTreeMap<String, usize>,
}

/// One part of the story with its missions, in playing order.
#[derive(Clone, Debug)]
struct StoryPart
{
    id: String,
    name: String,
    items: Vec<String>,
}

/// Something the save tells that is no item of the checklist.
#[derive(Clone, Debug)]
struct StoryEvent
{
    key: String,
    name: String,
    /// The missions in which it is decided; it cannot happen after them.
    decided_in: Vec<String>,
    state: ItemState,
}

/// One time in which items can be done.
#[derive(Clone, Debug)]
struct Window
{
    /// The saves it is for; `None` for all of them.
    only_for: Option<AppliesWhen>,
    after: Vec<Need>,
    /// One of these is enough.
    after_any: Vec<Need>,
    /// It closes with the first of these.
    until: Vec<String>,
    /// What closes it takes back what was done in it as well.
    is_taken_back: bool,
    /// What to know about the items; its risk is only here while it lasts.
    facts: Facts,
    risk: Option<Risk>,
}

/// What to read about some items in place of what their times say, in the saves that
/// `when` is for.
#[derive(Clone, Debug)]
struct OwnText
{
    when: AppliesWhen,
    items: Vec<String>,
    reward: Option<String>,
    note: Option<String>,
}

impl OwnText
{
    fn put_into(&self, facts: &mut Facts)
    {
        for (own, there) in [(&self.reward, &mut facts.reward), (&self.note, &mut facts.note)]
        {
            if let Some(own) = own
            {
                *there = (!own.is_empty()).then(|| return own.clone());
            }
        }
    }
}

/// So many of these items have to be done.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Need
{
    of: Vec<String>,
    done: usize,
}

/// `category/item`, as the references of `story.toml` are written.
pub fn item_key(category: &str, item: &str) -> String
{
    return format!("{category}/{item}");
}

/// What a save says about every event, by its key.
pub(super) type EventStates = BTreeMap<String, Option<bool>>;

impl Story
{
    /// The characters who can do an item, when not all of them can; else none.
    pub(super) fn who_can(&self, category: &str, item: &str) -> Vec<&str>
    {
        return self.characters.who_can(category, item);
    }

    pub(super) fn event_states(&self, fields: &SaveFields<'_>) -> EventStates
    {
        return self.events.iter().map(|event| return (event.key.clone(), event.state.evaluate(fields))).collect();
    }

    /// The time of the day at which a save goes on, where the package says how to read it.
    pub(super) fn time_in(&self, fields: &SaveFields<'_>) -> Option<TimeOfDay>
    {
        return self.clock.as_ref()?.in_save(fields);
    }

    /// The states that are read from the save, for the index of its arrays.
    pub(super) fn states(&self) -> impl Iterator<Item = &ItemState>
    {
        return self.events.iter().map(|event| return &event.state);
    }

    /// The story as one save has it. What an item has for such saves takes the place of
    /// what it has for all of them.
    pub(super) fn for_save(mut self, annotated: &AnnotatedLayout) -> Self
    {
        if self.own_texts.is_empty() && self.windows.iter().all(|window| return window.only_for.is_none())
        {
            return self;
        }
        let windows = &self.windows;
        let is_for_save = |index: &usize| {
            let only_for = windows.get(*index)?.only_for.as_ref();
            return only_for.map(|saves| return saves.holds(annotated));
        };
        self.windows_of.retain(|_, indices| {
            let has_own = indices.iter().any(|index| return is_for_save(index) == Some(true));
            indices.retain(|index| return is_for_save(index) == has_own.then_some(true));
            return !indices.is_empty();
        });
        for text in std::mem::take(&mut self.own_texts).iter().filter(|text| return text.when.holds(annotated))
        {
            for key in &text.items
            {
                for index in self.windows_of.get_mut(key).into_iter().flatten()
                {
                    // A time can be that of several items, and only this one reads otherwise.
                    let Some(mut own) = self.windows.get(*index).cloned() else
                    {
                        continue;
                    };
                    text.put_into(&mut own.facts);
                    *index = self.windows.len();
                    self.windows.push(own);
                }
            }
        }
        self.opens_in = self::schema::opening_parts(&self);
        return self;
    }

    fn add_window(&mut self, window: Window, items: Vec<String>)
    {
        for key in items
        {
            self.windows_of.entry(key).or_default().push(self.windows.len());
        }
        self.windows.push(window);
    }

    fn windows_of(&self, key: &str) -> impl Iterator<Item = &Window>
    {
        return self.windows_of.get(key).into_iter().flatten().filter_map(|index| return self.windows.get(*index));
    }

    fn event(&self, key: &str) -> Option<&StoryEvent>
    {
        return self.events.iter().find(|event| return event.key == key);
    }

    /// Whether an item opens only after `needed`, among other things.
    pub(super) fn asks_for(&self, key: &str, needed: &str) -> bool
    {
        let names = |need: &Need| return need.of.iter().any(|item| return item == needed);
        return self.windows_of(key).any(|window| return window.after.iter().chain(&window.after_any).any(names));
    }

    /// Whether `closer` ends the time of an item, or of something that is asked for
    /// before it.
    pub(super) fn leads_to_the_end_of(&self, key: &str, closer: &str) -> bool
    {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut left: Vec<&str> = self.windows_of.get_key_value(key).map(|(key, _)| return key.as_str()).into_iter().collect();
        while let Some(key) = left.pop()
        {
            if !seen.insert(key)
            {
                continue;
            }
            for window in self.windows_of(key)
            {
                let decides = |end: &String| {
                    return end == closer || self.event(end).is_some_and(|event| return event.decided_in.iter().any(|item| return item == closer));
                };
                if window.until.iter().any(decides)
                {
                    return true;
                }
                left.extend(window.after.iter().chain(&window.after_any).flat_map(|need| return &need.of).map(String::as_str));
            }
        }
        return false;
    }

    /// Everyone who gives the player something, as the package orders them.
    pub(super) fn people(&self) -> &[String]
    {
        return &self.people.names;
    }

    fn is_mission(&self, key: &str) -> bool
    {
        return self.parts.iter().any(|part| return part.items.iter().any(|item| return item == key));
    }
}
