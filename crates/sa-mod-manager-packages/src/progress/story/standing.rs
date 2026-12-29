//! Where one save stands in the story: what can be done now and until when, what
//! comes later, and what is missed.

use crate::prelude::*;
use super::{Characters, EventStates, Facts, People, Story, StoryPart, TimeOfDay, item_key};
use super::reading::{CountedCategory, KnownItem, StoryReading};
use super::road::{Milestone, mark_road, missions_of};
use super::super::prices::{Price, ShoppingList};
use super::super::report::CategoryProgress;
use super::super::schema::ProgressLayout;
use super::super::skills::SkillStanding;
use super::super::steps::{ItemSteps, NextStep};

/// When an item that is not done can be done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Availability
{
    Now
    {
        #[serde(skip_serializing_if = "Option::is_none")]
        ends: Option<Ending>,
    },
    Later(Waiting),
    Missed
    {
        by: MissedBy,
    },
    /// The save does not say.
    Unsaid,
}

impl Availability
{
    /// Whether the save says that it cannot be done now.
    pub fn is_shut(&self) -> bool
    {
        return matches!(self, Self::Later(_) | Self::Missed { .. });
    }

    /// What will end the time in which it can be done now, for good. What only
    /// shuts it for a while is none, but what is lost after that is.
    pub fn ending(&self) -> Option<&Ending>
    {
        return match self
        {
            Self::Now { ends } => ends.as_ref().and_then(Ending::for_good),
            Self::Later(_) | Self::Missed { .. } | Self::Unsaid => None,
        };
    }

    /// The same for an item that is done in steps: its time in the story can have
    /// come while the next step still waits.
    fn with_steps(self, steps: Option<&ItemSteps>) -> Self
    {
        let next = steps.and_then(|steps| return steps.next.as_ref());
        return match (self, next)
        {
            (Self::Now { ends }, Some(NextStep::Waits { until, .. })) => Self::Later(Waiting::until(until.clone(), ends)),
            (Self::Now { ends }, Some(NextStep::NotOpen)) => Self::Later(Waiting::until(None, ends)),
            (availability, _) => availability,
        };
    }
}

/// What ends the time in which something can be done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ending
{
    pub key: String,
    pub name: String,
    /// The mission that decides whether it happens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_in: Option<String>,
    /// How much is to be done before it can happen; nothing when it can now.
    pub away: usize,
    /// How many of those are missions.
    pub missions: usize,
    /// It is no step of the story: it can happen at any time, or never.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub at_any_time: bool,
    /// What has to be done until the item can be done again. An ending that has
    /// this is a pause, and nothing is lost by it, only by what comes `then`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub again_after: Vec<String>,
    /// It takes back what was done until then: doing it now is in vain.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub takes_back: bool,
    /// What ends it once it can be done again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<Box<Ending>>,
}

/// What something waits for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Waiting
{
    pub after: Vec<String>,
    /// The day of the game it waits for, when nothing has to be done before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub away: usize,
    pub missions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<Box<Ending>>,
    /// It opens only after the mission that decides whether it ends, so if that
    /// happens it never opens.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_without: bool,
}

impl Waiting
{
    /// Only time has to pass.
    fn until(from: Option<String>, ends: Option<Ending>) -> Self
    {
        return Self { from, ends: ends.map(Box::new), ..Self::default() };
    }
}

/// Why something can no longer be done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", content = "name", rename_all = "kebab-case")]
pub enum MissedBy
{
    /// It ended with this.
    Ended(String),
    /// It needs this, which can no longer be done.
    Lost(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemStanding
{
    #[serde(flatten)]
    pub availability: Availability,
    /// What the package says about it.
    #[serde(flatten)]
    pub facts: Facts,
    pub name: String,
    /// The name of its category.
    pub category: String,
}

/// One item that the story names, with what the map and the checklist find it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoryItem
{
    pub category_id: String,
    pub id: String,
    pub category: String,
    pub name: String,
}

impl StoryItem
{
    /// As the references of `story.toml` are written.
    pub fn key(&self) -> String
    {
        return item_key(&self.category_id, &self.id);
    }

    pub(super) fn new(key: &str, name: &str, category: &str) -> Self
    {
        let (category_id, id) = key.split_once('/').unwrap_or(("", key));
        return Self {
            category_id: category_id.to_string(),
            id: id.to_string(),
            category: category.to_string(),
            name: name.to_string(),
        };
    }

    pub(super) fn of(key: &str, standing: &ItemStanding) -> Self
    {
        return Self::new(key, &standing.name, &standing.category);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartState
{
    Done,
    /// One of its missions can be played.
    Current,
    Later,
}

/// One part of the story in this save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PartStanding
{
    pub id: String,
    pub name: String,
    pub state: PartState,
    /// Its missions that are done, and all of them.
    pub done: usize,
    pub total: usize,
    /// The missions that can be played now.
    pub next: Vec<StoryItem>,
}

/// Things that end with the same mission or choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Deadline
{
    #[serde(flatten)]
    pub ending: Ending,
    /// What can be done now and no longer then.
    pub items: Vec<StoryItem>,
    /// What can be done now, not for a while then, and again until this ends it.
    pub again: Vec<StoryItem>,
    /// What opens before that and ends with it as well.
    pub opening: Vec<StoryItem>,
    /// What never opens when it happens.
    pub never: Vec<StoryItem>,
}

impl Deadline
{
    fn of(ending: &Ending) -> Self
    {
        return Self { ending: ending.clone(), items: Vec::new(), again: Vec::new(), opening: Vec::new(), never: Vec::new() };
    }
}

#[derive(Clone, Debug, Default)]
pub struct StoryStanding
{
    pub parts: Vec<PartStanding>,
    /// What is done although the package says that it could not be yet: a
    /// mistake in the package.
    pub done_too_early: Vec<StoryItem>,
    /// The mission that opens next, when none can be played.
    pub next_mission: Option<StoryItem>,
    /// The missions of each of the `parts`, in playing order.
    road: Vec<Vec<Milestone>>,
    /// The items that are not done, by their key.
    items: BTreeMap<String, ItemStanding>,
    opens_in: BTreeMap<String, usize>,
    people: People,
    characters: Characters,
    /// How the story stands to what is done too early, by its key.
    too_early: BTreeMap<String, Availability>,
}

/// As the commands print it: the parts, what ends next, and every open item.
impl Serialize for StoryStanding
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(Serialize)]
        struct Printed<'a>
        {
            parts: &'a [PartStanding],
            #[serde(skip_serializing_if = "Option::is_none")]
            next_mission: Option<&'a StoryItem>,
            endings: Vec<Deadline>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            pauses: Vec<Deadline>,
            #[serde(skip_serializing_if = "<[StoryItem]>::is_empty")]
            done_too_early: &'a [StoryItem],
            items: &'a BTreeMap<String, ItemStanding>,
        }
        return Printed {
            parts: &self.parts,
            next_mission: self.next_mission.as_ref(),
            endings: self.deadlines(),
            pauses: self.pauses(),
            done_too_early: &self.done_too_early,
            items: &self.items,
        }
        .serialize(serializer);
    }
}

impl StoryStanding
{
    /// Where a save stands whose checklist is `categories`.
    pub fn new(
        story: &Story,
        progress: &ProgressLayout,
        categories: &[CategoryProgress],
        events: &EventStates,
        steps: &BTreeMap<String, ItemSteps>,
    ) -> Self
    {
        let mut items = BTreeMap::new();
        let mut counted = BTreeMap::new();
        for (definition, category) in progress.categories.iter().zip(categories)
        {
            if category.missing > category.missing_items.len()
            {
                counted.insert(definition.id.as_str(), CountedCategory { done: category.done, total: category.total });
            }
            for (item, state) in definition.items.iter().zip(&category.item_states)
            {
                if category.left_out_items.iter().any(|left_out| return left_out.id == item.id)
                {
                    continue;
                }
                let known = KnownItem { name: &item.name, category: &definition.name, done: *state };
                items.insert(item_key(&definition.id, &item.id), known);
            }
        }
        let reading = StoryReading::new(story, events, items, counted);
        let standings: BTreeMap<String, ItemStanding> = reading
            .items
            .iter()
            .filter(|(_, item)| return item.done != Some(true))
            .map(|(key, item)| {
                let (availability, facts) = reading.availability(key);
                let steps = steps.get(key);
                let availability = availability.with_steps(steps);
                // Nothing done of what has not opened yet goes without saying.
                let is_told = |steps: &&ItemSteps| return steps.done > 0 || steps.next.is_some() || !availability.is_shut();
                let steps = steps.filter(is_told).cloned();
                let standing = ItemStanding {
                    availability,
                    facts: Facts { steps, ..facts },
                    name: item.name.to_string(),
                    category: item.category.to_string(),
                };
                return (key.clone(), standing);
            })
            .collect();
        let mut parts = Vec::new();
        let mut road = Vec::new();
        // The place each part of the story has among those this save has.
        let mut places = BTreeMap::new();
        for (index, part) in story.parts.iter().enumerate()
        {
            if let Some(standing) = part_standing(part, &reading, &standings)
            {
                places.insert(index, parts.len());
                parts.push(standing);
                road.push(missions_of(part, &reading));
            }
        }
        mark_road(&mut road, story, &reading, &standings);
        let opens_in = story
            .opens_in
            .iter()
            .filter_map(|(key, part)| return places.get(part).map(|place| return (key.clone(), *place)))
            .collect();
        let early: Vec<(&String, &KnownItem<'_>)> =
            reading.items.iter().filter(|(key, item)| return item.done == Some(true) && reading.could_not_open(key)).collect();
        let too_early = early.iter().map(|(key, _)| return ((*key).clone(), reading.availability(key).0)).collect();
        let done_too_early = early.into_iter().map(|(key, item)| return StoryItem::new(key, item.name, item.category)).collect();
        let next_mission = if parts.iter().any(|part| return part.state == PartState::Current) { None } else { next_mission(story, &standings) };
        return Self { parts, done_too_early, next_mission, road, items: standings, opens_in, people: story.people.clone(), characters: story.characters.clone(), too_early };
    }

    /// How the story stands to an item that is done and that it could not have
    /// offered yet.
    pub(in crate::progress) fn too_early(&self, key: &str) -> Option<&Availability>
    {
        return self.too_early.get(key);
    }

    /// Tell at each item which skill is still too low for it.
    pub(in crate::progress) fn ask_for_training(&mut self, skills: &[SkillStanding])
    {
        for skill in skills
        {
            for (key, low) in skill.too_low_for()
            {
                if let Some(item) = self.items.get_mut(key)
                {
                    item.facts.training.push(low);
                }
            }
        }
    }

    /// Tell at each item with hours of its own, that could be started otherwise, at
    /// what time the save goes on.
    pub(in crate::progress) fn tell_the_time(&mut self, time: Option<TimeOfDay>)
    {
        for item in self.items.values_mut().filter(|item| return matches!(item.availability, Availability::Now { .. }))
        {
            if let Some(hours) = &mut item.facts.hours
            {
                hours.save_is_at = time;
            }
        }
    }

    /// Tell at each item what it costs.
    pub(in crate::progress) fn ask_for_money(&mut self, prices: BTreeMap<String, Price>)
    {
        for (key, price) in prices
        {
            if let Some(item) = self.items.get_mut(&key)
            {
                item.facts.price = Some(price);
            }
        }
    }

    /// What everything of a category that can still be bought costs; nothing
    /// when nothing of it is for sale.
    pub fn shopping_list(&self, category: &str) -> Option<ShoppingList>
    {
        let is_of_category = |key: &str| return key.split_once('/').is_some_and(|(of, _)| return of == category);
        let prices = self
            .items
            .iter()
            .filter(|(key, item)| return is_of_category(key) && !matches!(item.availability, Availability::Missed { .. }))
            .filter_map(|(_, item)| return Some((item.facts.price.as_ref()?, matches!(item.availability, Availability::Now { .. }))));
        return ShoppingList::of(prices);
    }

    /// The parts of the story in playing order, each with its missions.
    pub fn road(&self) -> impl Iterator<Item = (&PartStanding, &[Milestone])>
    {
        return self.parts.iter().zip(self.road.iter().map(Vec::as_slice));
    }

    /// What a mission of the story brings and takes; nothing for any other item.
    pub fn milestone(&self, category: &str, item: &str) -> Option<&Milestone>
    {
        return self.road.iter().flatten().find(|milestone| return milestone.mission.category_id == category && milestone.mission.id == item);
    }

    /// Whether an item is a mission that can be played now, with which the story goes on.
    pub fn goes_on_with(&self, category: &str, item: &str) -> bool
    {
        return self.parts.iter().flat_map(|part| return &part.next).any(|next| return next.category_id == category && next.id == item);
    }

    /// Who gives the player an item, done or not.
    pub fn giver_of(&self, category: &str, item: &str) -> Option<&str>
    {
        let place = self.people.giver_of.get(&item_key(category, item))?;
        return self.people.names.get(*place).map(String::as_str);
    }

    /// Everyone who gives something, in the order in which the package names them.
    pub fn people(&self) -> &[String]
    {
        return &self.people.names;
    }

    /// The characters who can do an item, when not all of them can; else none.
    pub fn who_can(&self, category: &str, item: &str) -> Vec<&str>
    {
        return self.characters.who_can(category, item);
    }

    /// Everyone the player can be, in the order in which the package names them.
    pub fn characters(&self) -> &[String]
    {
        return &self.characters.names;
    }

    /// When an item can be done; nothing when it is done already.
    pub fn of(&self, category: &str, item: &str) -> Option<&ItemStanding>
    {
        return self.items.get(&item_key(category, item));
    }

    pub fn items(&self) -> impl Iterator<Item = (&str, &ItemStanding)>
    {
        return self.items.iter().map(|(key, item)| return (key.as_str(), item));
    }

    /// The place, among the parts of the story, of the one in which an item opens.
    pub fn opens_in(&self, category: &str, item: &str) -> Option<usize>
    {
        return self.opens_in.get(&item_key(category, item)).copied();
    }

    /// The items that opened between an earlier save and this one.
    pub fn opened_since(&self, earlier: &StoryStanding) -> Vec<StoryItem>
    {
        let was_later = |key: &str| {
            return earlier.items.get(key).is_some_and(|item| return matches!(item.availability, Availability::Later(_)));
        };
        return self
            .items
            .iter()
            .filter(|(key, item)| return matches!(item.availability, Availability::Now { .. }) && was_later(key))
            .map(|(key, item)| return StoryItem::of(key, item))
            .collect();
    }

    /// What can no longer be done.
    /// Whether something that is open now ends for good, and whether something was missed.
    pub fn has_ending_and_missed(&self) -> [bool; 2]
    {
        let is_any = |is_so: fn(&Availability) -> bool| return self.items.values().any(|item| return is_so(&item.availability));
        return [is_any(|now| return now.ending().is_some()), is_any(|now| return matches!(now, Availability::Missed { .. }))];
    }

    pub fn missed(&self) -> Vec<StoryItem>
    {
        return self
            .items
            .iter()
            .filter(|(_, item)| return matches!(item.availability, Availability::Missed { .. }))
            .map(|(key, item)| return StoryItem::of(key, item))
            .collect();
    }

    /// What ends for good, the nearest first. What nothing that is open now ends
    /// with comes last.
    pub fn deadlines(&self) -> Vec<Deadline>
    {
        let mut deadlines: Vec<Deadline> = Vec::new();
        for (key, item) in &self.items
        {
            let ending = match &item.availability
            {
                Availability::Now { ends } => ends.as_ref(),
                Availability::Later(waiting) => waiting.ends.as_deref(),
                Availability::Missed { .. } | Availability::Unsaid => None,
            };
            let Some(ending) = ending.and_then(Ending::for_good) else
            {
                continue;
            };
            let index = deadlines.iter().position(|deadline| return deadline.ending.key == ending.key).unwrap_or_else(|| {
                deadlines.push(Deadline::of(ending));
                return deadlines.len().saturating_sub(1);
            });
            if let Some(deadline) = deadlines.get_mut(index)
            {
                let items = match &item.availability
                {
                    Availability::Later(waiting) if waiting.only_without => &mut deadline.never,
                    Availability::Now { ends: Some(ending) } if ending.is_pause() => &mut deadline.again,
                    availability if availability.ending().is_none() => &mut deadline.opening,
                    _ => &mut deadline.items,
                };
                items.push(StoryItem::of(key, item));
            }
        }
        deadlines.sort_by(|one, other| {
            let rank = |deadline: &Deadline| {
                return (deadline.items.is_empty(), deadline.ending.urgency(), deadline.ending.at_any_time, deadline.ending.away);
            };
            return rank(one).cmp(&rank(other)).then_with(|| return one.ending.name.cmp(&other.ending.name));
        });
        return deadlines;
    }

    /// What can be done now, not for a while then, and again later, the nearest
    /// first.
    pub fn pauses(&self) -> Vec<Deadline>
    {
        let mut pauses: Vec<Deadline> = Vec::new();
        for (key, item) in &self.items
        {
            let Availability::Now { ends: Some(ending) } = &item.availability else
            {
                continue;
            };
            if !ending.is_pause()
            {
                continue;
            }
            // One mission can shut things that open again at different times.
            let is_same = |pause: &Deadline| return pause.ending.key == ending.key && pause.ending.again_after == ending.again_after;
            match pauses.iter_mut().find(|pause| return is_same(pause))
            {
                Some(pause) => pause.items.push(StoryItem::of(key, item)),
                None => pauses.push(Deadline { items: vec![StoryItem::of(key, item)], ..Deadline::of(ending) }),
            }
        }
        pauses.sort_by(|one, other| {
            return (one.ending.away, &one.ending.name).cmp(&(other.ending.away, &other.ending.name));
        });
        return pauses;
    }
}

/// The mission that is the least away of those that cannot be played yet.
fn next_mission(story: &Story, standings: &BTreeMap<String, ItemStanding>) -> Option<StoryItem>
{
    return story
        .parts
        .iter()
        .flat_map(|part| return &part.items)
        .filter_map(|key| return standings.get_key_value(key))
        .filter_map(|(key, standing)| match &standing.availability
        {
            Availability::Later(waiting) => return Some((waiting.away, StoryItem::of(key, standing))),
            _ => return None,
        })
        .min_by_key(|(away, _)| return *away)
        .map(|(_, item)| return item);
}

/// One part of the story, unless this save has none of its missions.
fn part_standing(part: &StoryPart, reading: &StoryReading<'_>, standings: &BTreeMap<String, ItemStanding>) -> Option<PartStanding>
{
    let missions: Vec<(&String, &KnownItem<'_>)> =
        part.items.iter().filter_map(|key| return reading.items.get_key_value(key)).collect();
    if missions.is_empty()
    {
        return None;
    }
    let left: Vec<(&String, &ItemStanding)> =
        missions.iter().filter_map(|(key, _)| return standings.get_key_value(*key)).collect();
    let next: Vec<StoryItem> = left
        .iter()
        .filter(|(_, standing)| return matches!(standing.availability, Availability::Now { .. }))
        .map(|(key, standing)| return StoryItem::of(key, standing))
        .collect();
    // A mission that a choice took away keeps no part open.
    let can_go_on = left.iter().any(|(_, standing)| return !matches!(standing.availability, Availability::Missed { .. }));
    return Some(PartStanding {
        id: part.id.clone(),
        name: part.name.clone(),
        state: if !can_go_on { PartState::Done } else if next.is_empty() { PartState::Later } else { PartState::Current },
        done: missions.iter().filter(|(_, item)| return item.done == Some(true)).count(),
        total: missions.len(),
        next,
    });
}
