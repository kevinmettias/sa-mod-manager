//! `story.toml`: when the items of a checklist can be done. A package names the
//! parts of its story, what each item opens after and what closes it for good;
//! [`standing`] says what that means for one save.

mod facts;
mod reading;
mod schema;
mod standing;
#[cfg(test)]
mod tests;
mod words;

use crate::prelude::*;
use super::save_fields::SaveFields;
use super::state::ItemState;
use self::facts::Risk;

pub use self::facts::{FactKind, Facts, LowSkill};
pub use self::schema::parse_story;
pub use self::standing::{Availability, Deadline, Ending, ItemStanding, MissedBy, PartStanding, PartState, StoryItem, StoryStanding, Waiting};
pub use self::words::{Urgency, WhenRow};

/// The story of one package, with every reference resolved.
#[derive(Clone, Debug, Default)]
pub struct Story
{
    parts: Vec<StoryPart>,
    events: Vec<StoryEvent>,
    windows: Vec<Window>,
    /// The windows of each item, by its key, in the order they are declared.
    windows_of: BTreeMap<String, Vec<usize>>,
    /// The part in which each item opens, by its key.
    opens_in: BTreeMap<String, usize>,
    people: People,
    characters: Characters,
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
    after: Vec<Need>,
    /// One of these is enough.
    after_any: Vec<Need>,
    /// It closes with the first of these.
    until: Vec<String>,
    /// What to know about the items; its risk is only here while it lasts.
    facts: Facts,
    risk: Option<Risk>,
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
    pub(super) fn event_states(&self, fields: &SaveFields<'_>) -> EventStates
    {
        return self.events.iter().map(|event| return (event.key.clone(), event.state.evaluate(fields))).collect();
    }

    /// The states that are read from the save, for the index of its arrays.
    pub(super) fn states(&self) -> impl Iterator<Item = &ItemState>
    {
        return self.events.iter().map(|event| return &event.state);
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

    fn is_mission(&self, key: &str) -> bool
    {
        return self.parts.iter().any(|part| return part.items.iter().any(|item| return item == key));
    }
}
