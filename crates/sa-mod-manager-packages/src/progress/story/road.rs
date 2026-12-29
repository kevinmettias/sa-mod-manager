//! The missions of the story in playing order, and what each of them brings and takes in
//! one save: what can be done once it is done, who gives missions from then on, and what
//! can no longer be done.

use crate::prelude::*;
use super::{Story, StoryPart};
use super::reading::StoryReading;
use super::standing::{Availability, Ending, ItemStanding, StoryItem};

/// One mission on the way through the story.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Milestone
{
    pub mission: StoryItem,
    /// The missions that open with it.
    pub leads_to: Vec<StoryItem>,
    /// What opens with it and is no mission itself.
    pub opens: Vec<StoryItem>,
    /// Who gives missions from then on, and none before.
    pub people: Vec<String>,
    /// What can no longer be done after it.
    pub ends: Vec<StoryItem>,
}

impl Milestone
{
    /// Whether something else than the story goes on with it.
    pub fn changes_something(&self) -> bool
    {
        return !self.opens.is_empty() || !self.people.is_empty() || !self.ends.is_empty();
    }
}

/// The missions of one part. One that this save does not have is left out.
pub(super) fn missions_of(part: &StoryPart, reading: &StoryReading<'_>) -> Vec<Milestone>
{
    let known = part.items.iter().filter_map(|key| return reading.items.get_key_value(key));
    return known
        .map(|(key, item)| {
            let mission = StoryItem::new(key, item.name, item.category);
            return Milestone { mission, leads_to: Vec::new(), opens: Vec::new(), people: Vec::new(), ends: Vec::new() };
        })
        .collect();
}

/// Tell each mission on the road what it brings and takes.
pub(super) fn mark_road<'a>(road: &mut [Vec<Milestone>], story: &'a Story, reading: &StoryReading<'a>, standings: &BTreeMap<String, ItemStanding>)
{
    let missions = road.iter().flatten().map(|milestone| return milestone.mission.key());
    // By how far along the road each mission lies.
    let places: BTreeMap<String, usize> = missions.enumerate().map(|(place, key)| return (key, place)).collect();
    let mut marks = Marks::default();
    for (key, standing) in story.windows_of.keys().filter_map(|key| return standings.get_key_value(key).map(|(_, standing)| return (key, standing)))
    {
        let item = StoryItem::of(key, standing);
        if let Some(place) = opener(key, standing, reading, &places)
        {
            let opened = if places.contains_key(key) { &mut marks.leads_to } else { &mut marks.opens };
            opened.entry(place).or_default().push(item.clone());
        }
        if let Some(place) = closer(standing, story, reading, &places)
        {
            marks.ends.entry(place).or_default().push(item);
        }
    }
    marks.people = people(story, reading, standings, &places);
    for (place, milestone) in road.iter_mut().flatten().enumerate()
    {
        milestone.leads_to = marks.leads_to.remove(&place).unwrap_or_default();
        milestone.opens = marks.opens.remove(&place).unwrap_or_default();
        milestone.ends = marks.ends.remove(&place).unwrap_or_default();
        milestone.people = marks.people.remove(&place).unwrap_or_default();
    }
}

/// By the place of the mission.
#[derive(Default)]
struct Marks
{
    leads_to: BTreeMap<usize, Vec<StoryItem>>,
    opens: BTreeMap<usize, Vec<StoryItem>>,
    ends: BTreeMap<usize, Vec<StoryItem>>,
    people: BTreeMap<usize, Vec<String>>,
}

/// The mission after which an item that waits can be done: the last one before it. None
/// where something else than a mission stands before it too.
fn opener<'a>(key: &'a str, standing: &ItemStanding, reading: &StoryReading<'a>, places: &BTreeMap<String, usize>) -> Option<usize>
{
    let Availability::Later(waiting) = &standing.availability else
    {
        return None;
    };
    if waiting.only_without
    {
        return None;
    }
    let steps = reading.steps_to(key)?;
    let on_the_road: Option<Vec<usize>> = steps.iter().map(|step| return places.get(*step).copied()).collect();
    return on_the_road?.into_iter().max();
}

/// The mission that ends the time of an item for good, or decides that it ends.
fn closer(standing: &ItemStanding, story: &Story, reading: &StoryReading<'_>, places: &BTreeMap<String, usize>) -> Option<usize>
{
    let ending = match &standing.availability
    {
        Availability::Now { ends } => ends.as_ref()?.for_good()?,
        Availability::Later(waiting) => waiting.ends.as_ref()?.for_good()?,
        Availability::Missed { .. } | Availability::Unsaid => return None,
    };
    let Ending { key, decided_in: Some(decided_in), .. } = ending else
    {
        return places.get(&ending.key).copied();
    };
    let deciding = story.event(key)?.decided_in.iter().find(|mission| return reading.name(mission) == *decided_in);
    return places.get(deciding?).copied();
}

/// Who gives a mission for the first time once a mission is done, by the place of that one.
fn people<'a>(story: &'a Story, reading: &StoryReading<'a>, standings: &BTreeMap<String, ItemStanding>, places: &BTreeMap<String, usize>) -> BTreeMap<usize, Vec<String>>
{
    let mut known: BTreeSet<usize> = BTreeSet::new();
    // The place of the mission that opens the first of theirs.
    let mut first: BTreeMap<usize, usize> = BTreeMap::new();
    for (key, giver) in story.people.giver_of.iter().filter(|(key, _)| return places.contains_key(*key))
    {
        match standings.get(key).filter(|standing| return matches!(standing.availability, Availability::Later(_)))
        {
            // Done, or to be done now.
            None =>
            {
                known.insert(*giver);
            }
            Some(standing) =>
            {
                if let Some(place) = opener(key, standing, reading, places)
                {
                    let earliest = first.entry(*giver).or_insert(place);
                    *earliest = place.min(*earliest);
                }
            }
        }
    }
    let mut met: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (giver, place) in first.into_iter().filter(|(giver, _)| return !known.contains(giver))
    {
        met.entry(place).or_default().extend(story.people.names.get(giver).cloned());
    }
    return met;
}
