//! Which items the checklist lists, and how they are put together: by category,
//! by region or district, or by how far they are from where the player is.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, KnownPlace, MarkerKey};
use super::super::progress_marks::share_of;
use super::sections::{When, when_of};
use super::story_card;
use super::super::compact_text::plainly;
use super::super::page_parts::{counted, thousands};
use crate::capabilities::progress::{Availability, CategoryProgress, ExportedGroup, ExportedItem, GameGain, ItemStanding, NeededPart, NextGain, PartStanding, StoryStanding};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::MarkerState;
use crate::capabilities::world_map::regions::{ELSEWHERE, KeptTallies, RegionTallies, Tally, WITHOUT_PLACE, region_name, tallies};

/// How many items the list of the nearest ones shows.
const NEAREST_DRAWN: usize = 200;

/// What the list by distance is remembered by.
const NEAREST: &str = "nearest";

/// Less than this of the game's own percentage is none that its figures would show.
const LEAST_WORTH: f64 = 0.005;

/// The group of items whose place the game's files do not give.
pub(super) const NO_PLACE: &str = WITHOUT_PLACE;
/// The group of items that lie in no district.
pub(super) const NO_AREA: &str = "Outside every district";
/// The group of items that the package ties to no part of the story.
const NO_PART: &str = "In no part of the story";
/// The group of items that nobody in particular gives.
const NO_PERSON: &str = "Not given by anyone";

/// One item as the checklist lists it.
pub(super) struct ListedItem
{
    pub(super) category_id: String,
    pub(super) category: String,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) state: MarkerState,
    pub(super) place: Option<KnownPlace>,
    /// Whether the game's own 100% needs it; `None` when the package does not say.
    pub(super) is_needed: Option<bool>,
    /// What it adds to the game's own percentage; `None` when it is done or adds nothing.
    pub(super) worth: Option<NextGain>,
    /// The district, unless the name or the heading of the list says it.
    pub(super) hint: String,
    /// When it can be done; `None` when it is done or the package does not say.
    pub(super) standing: Option<ItemStanding>,
    /// Who gives it, unless the heading of the list says it.
    pub(super) person: Option<String>,
    /// Who of the characters can do it, when not all of them can.
    pub(super) characters: Vec<String>,
}

impl ListedItem
{
    /// Its name for a map.
    pub(super) fn key(&self) -> MarkerKey
    {
        return MarkerKey { category: self.category_id.clone(), item: self.id.clone() };
    }

    /// How far it is from where the player is.
    pub(super) fn distance(&self) -> Option<f64>
    {
        return self.place.as_ref()?.distance;
    }
}

/// One category in a group of several, and how many of its items are left there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind
{
    pub(super) category: usize,
    pub(super) left: usize,
    /// How many of those can be done now.
    pub(super) now: usize,
    /// Whether the package says of any of the others that it has to wait.
    has_waiting: bool,
}

impl Kind
{
    /// Whether none of it can be done yet.
    pub(super) fn is_later(&self) -> bool
    {
        return self.now == 0 && self.has_waiting;
    }
}

/// The kinds of what is not done: first those with something to do now, then
/// the most first, and then as the checklist has them.
fn kinds_left(items: &[&Seen<'_>]) -> Vec<Kind>
{
    let mut kinds: Vec<Kind> = Vec::new();
    for item in items.iter().filter(|item| return item.state != MarkerState::Done)
    {
        let open = OpenNow::of(std::iter::once(*item));
        match kinds.iter_mut().find(|kind| return kind.category == item.category_index)
        {
            Some(kind) =>
            {
                kind.left = kind.left.saturating_add(1);
                kind.now = kind.now.saturating_add(open.now);
                kind.has_waiting |= open.shut > 0;
            }
            None => kinds.push(Kind { category: item.category_index, left: 1, now: open.now, has_waiting: open.shut > 0 }),
        }
    }
    kinds.sort_by_key(|kind| return (kind.now == 0, std::cmp::Reverse(kind.left), kind.category));
    return kinds;
}

/// Items under one heading.
pub(super) struct ItemGroup
{
    /// What the group is remembered by while it is open.
    pub(super) key: String,
    pub(super) name: String,
    pub(super) done: usize,
    pub(super) total: usize,
    pub(super) percent: f64,
    /// What is left, in words.
    pub(super) left: String,
    /// How much of that can be done now.
    pub(super) open: OpenNow,
    /// The game's own 100% needs nothing of it.
    pub(super) is_extra: bool,
    /// The player goes for it.
    pub(super) is_goal: bool,
    /// What a category adds to the game's own percentage, where that is known.
    pub(super) gain: Option<GameGain>,
    /// What is left of it adds so much to that percentage.
    pub(super) worth: f64,
    /// The category it is, when it is one.
    pub(super) category: Option<usize>,
    /// The city or county that most of it lies in, when it is a district.
    pub(super) region: Option<String>,
    /// The categories of what is left in a group of several, the most first.
    pub(super) kinds: Vec<Kind>,
    /// The same of what is listed, which a filter or a search picks from the group.
    pub(super) listed_kinds: Vec<Kind>,
    pub(super) items: Vec<ListedItem>,
    /// What the filter leaves out of a category, where that and the items are all of it. A
    /// board of numbers shows it too, so that nothing moves when one of them is done.
    pub(super) beside: Option<Vec<ListedItem>>,
    /// How many of the items are drawn. A file gets all of them.
    pub(super) drawn: usize,
    /// What the list leaves out, in words.
    pub(super) note: Option<String>,
}

/// What of the game a group is, where the map can show just that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MapPart
{
    District(String),
    /// What this person gives.
    Person(String),
}

impl ItemGroup
{
    pub(super) fn is_complete(&self) -> bool
    {
        return self.total > 0 && self.done >= self.total;
    }

    /// `+5.2%`, what is left of it adds to the game's own percentage.
    pub(super) fn worth_in_figures(&self) -> Option<String>
    {
        return worth_in_figures(self.worth);
    }

    /// The part of the map that has its items; none for the rest that belongs nowhere.
    pub(super) fn on_the_map(&self) -> Option<MapPart>
    {
        return match self.key.split_once(':')?
        {
            ("area", name) if name != NO_AREA && name != NO_PLACE => Some(MapPart::District(name.to_string())),
            ("person", name) if !name.is_empty() => Some(MapPart::Person(name.to_string())),
            _ => None,
        };
    }

    /// Whether some of its items are nearer than others, as far as is known.
    pub(super) fn can_stand_by_distance(&self) -> bool
    {
        let mut distances = self.items.iter().filter_map(ListedItem::distance);
        let Some(first) = distances.next() else
        {
            return false;
        };
        return distances.any(|distance| return distance.total_cmp(&first).is_ne());
    }

    /// Put what lies nearest first, and what has no place last.
    pub(super) fn put_nearest_first(&mut self)
    {
        self.items.sort_by(|one, other| {
            return match (one.distance(), other.distance())
            {
                (Some(left), Some(right)) => left.total_cmp(&right),
                (one, other) => one.is_none().cmp(&other.is_none()),
            };
        });
    }

    /// Whether its items stand by how far they are from the player.
    pub(super) fn is_by_distance(&self) -> bool
    {
        return self.key == NEAREST;
    }

    /// Who gives what is in it, when it is put together by that.
    pub(super) fn person(&self) -> Option<&str>
    {
        return self.key.strip_prefix(PERSON_KEY).filter(|name| return !name.is_empty());
    }

    /// The mission that takes back all that can be done of it now.
    pub(super) fn taken_back_by(&self) -> Option<&str>
    {
        let in_vain = self.items.iter().filter_map(|item| return item.standing.as_ref()).find(|standing| return standing.is_in_vain());
        return match in_vain.filter(|_| return self.open.is_in_vain()).map(|standing| return &standing.availability)
        {
            Some(Availability::Now { ends: Some(ending) }) => Some(ending.name.as_str()),
            _ => None,
        };
    }

    /// When what is left of it can be done.
    pub(super) fn when(&self) -> When
    {
        if self.done >= self.total
        {
            return When::Done;
        }
        return match (self.open.now, self.open.now_in_words())
        {
            (0, Some(_)) => When::Later,
            (0, None) => When::Unsaid,
            _ => When::Now,
        };
    }

    /// The same of what is listed of a category: a search may find only what
    /// waits, where something else of the category can be done now.
    pub(super) fn when_listed(&self) -> When
    {
        return match self.listed_kinds.first()
        {
            _ if self.items.is_empty() => self.when(),
            None => When::Done,
            Some(kind) if kind.is_later() => When::Later,
            Some(_) => When::Now,
        };
    }

    /// All that is said of what is left: `7 missing, 3 now, 1 ends, extra content`.
    pub(super) fn left_in_words(&self) -> String
    {
        let extra = self.is_extra.then(|| return EXTRA_CONTENT.to_string());
        let words = [Some(self.left.clone()), self.open.now_in_words(), self.open.ending_in_words(), extra];
        return words.into_iter().flatten().collect::<Vec<_>>().join(", ");
    }

    /// The group as it is written to a file.
    pub(super) fn exported(&self) -> ExportedGroup
    {
        let items = self.items.iter().map(|item| {
            return ExportedItem {
                category_id: item.category_id.clone(),
                category: item.category.clone(),
                id: item.id.clone(),
                name: item.name.clone(),
                is_done: match item.state
                {
                    MarkerState::Done => Some(true),
                    MarkerState::Missing => Some(false),
                    MarkerState::Unknown => None,
                },
                place: item.place.clone(),
                is_needed: item.is_needed,
                standing: item.standing.clone(),
            };
        });
        return ExportedGroup { name: self.name.clone(), done: self.done, total: self.total, items: items.collect() };
    }
}

/// What the user wants to see.
pub(super) struct ListingRequest<'a>
{
    pub(super) grouping: ChecklistGrouping,
    pub(super) filter: ChecklistFilter,
    /// Leave out what the game's own 100% does not need.
    pub(super) counted_only: bool,
    /// Only what lies in this city or county.
    pub(super) region: Option<&'a str>,
    /// Only what this one of the characters can do.
    pub(super) character: Option<&'a str>,
    /// In lower case and without spaces around it.
    pub(super) search: &'a str,
}

impl ListingRequest<'_>
{
    /// The items that are counted, whether the filter lists them or not.
    fn counts(&self, item: &Seen<'_>) -> bool
    {
        let is_there = self.region.is_none_or(|wanted| {
            return item.region() == wanted;
        });
        let can_do = |wanted: &str| return item.characters.is_empty() || item.characters.contains(&wanted);
        return is_there && self.character.is_none_or(can_do) && (!self.counted_only || item.is_needed == Some(true));
    }
}

impl ListingRequest<'_>
{
    fn lets_through(&self, item: &Seen<'_>) -> bool
    {
        let is_done = item.state == MarkerState::Done;
        let availability = item.standing.map(|standing| return &standing.availability);
        return match self.filter
        {
            ChecklistFilter::ToDo => !is_done,
            // What the package or the save says nothing about may well be open.
            ChecklistFilter::Now =>
            {
                !is_done && !matches!(availability, Some(Availability::Later(_) | Availability::Missed { .. }))
            }
            ChecklistFilter::Ending => availability.and_then(Availability::ending).is_some(),
            ChecklistFilter::Missed => matches!(availability, Some(Availability::Missed { .. })),
            ChecklistFilter::All => true,
            ChecklistFilter::Done => is_done,
        };
    }

    fn finds(&self, item: &Seen<'_>) -> bool
    {
        let area = item.place.and_then(KnownPlace::district);
        let told: Vec<&str> = [Some(item.name), Some(item.category), item.person, area].into_iter().flatten().collect();
        let left = SearchWords::new(self.search).left_by(&told);
        return left.iter().all(|word| return item.standing.is_some_and(|standing| return standing.facts.have_word(word)));
    }
}

/// One item of the checklist with all that is known about it.
struct Seen<'a>
{
    category_index: usize,
    category_id: &'a str,
    category: &'a str,
    id: &'a str,
    name: &'a str,
    state: MarkerState,
    place: Option<&'a KnownPlace>,
    is_needed: Option<bool>,
    worth: Option<&'a NextGain>,
    standing: Option<&'a ItemStanding>,
    /// The place of the part of the story in which it opens, among all parts.
    part: Option<usize>,
    person: Option<&'a str>,
    /// Who of the characters can do it, when not all of them can.
    characters: Vec<&'a str>,
}

impl Seen<'_>
{
    fn listed(&self, hint: String) -> ListedItem
    {
        return ListedItem {
            category_id: self.category_id.to_string(),
            category: self.category.to_string(),
            id: self.id.to_string(),
            name: self.name.to_string(),
            state: self.state,
            place: self.place.cloned(),
            is_needed: self.is_needed,
            worth: self.worth.copied(),
            hint,
            standing: self.standing.cloned(),
            person: self.person.map(str::to_string),
            characters: self.characters.iter().map(|name| return (*name).to_string()).collect(),
        };
    }
}

/// What the list can be put together by now: `None` while the places it needs
/// are still being read, and by category when there are none.
pub(super) fn grouping_to_show(wanted: ChecklistGrouping, is_known: bool, is_placing: bool) -> Option<ChecklistGrouping>
{
    return match wanted
    {
        ChecklistGrouping::Area | ChecklistGrouping::Region | ChecklistGrouping::Nearest if !is_known =>
        {
            (!is_placing).then_some(ChecklistGrouping::Category)
        }
        ChecklistGrouping::Story | ChecklistGrouping::Person if !is_known => Some(ChecklistGrouping::Category),
        ChecklistGrouping::Category
        | ChecklistGrouping::Area
        | ChecklistGrouping::Region
        | ChecklistGrouping::Nearest
        | ChecklistGrouping::Story
        | ChecklistGrouping::Person => Some(wanted),
    };
}

/// How many items each filter would list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FilterCounts
{
    to_do: usize,
    now: usize,
    ending: usize,
    missed: usize,
    all: usize,
    done: usize,
}

impl FilterCounts
{
    pub(super) fn of(&self, filter: ChecklistFilter) -> usize
    {
        return match filter
        {
            ChecklistFilter::ToDo => self.to_do,
            ChecklistFilter::Now => self.now,
            ChecklistFilter::Ending => self.ending,
            ChecklistFilter::Missed => self.missed,
            ChecklistFilter::All => self.all,
            ChecklistFilter::Done => self.done,
        };
    }

    fn count(seen: &[Seen<'_>], search: &str) -> Self
    {
        let request = |filter: ChecklistFilter| {
            return ListingRequest { grouping: ChecklistGrouping::Category, filter, counted_only: false, region: None, character: None, search };
        };
        let found: Vec<&Seen<'_>> = seen.iter().filter(|item| return request(ChecklistFilter::All).finds(item)).collect();
        let count = |filter: ChecklistFilter| {
            let request = request(filter);
            return found.iter().filter(|item| return request.lets_through(item)).count();
        };
        return Self {
            to_do: count(ChecklistFilter::ToDo),
            now: count(ChecklistFilter::Now),
            ending: count(ChecklistFilter::Ending),
            missed: count(ChecklistFilter::Missed),
            all: count(ChecklistFilter::All),
            done: count(ChecklistFilter::Done),
        };
    }
}

/// How many items each filter would list, whatever the filter of the request.
pub(super) fn filter_counts(checklist: &Checklist, request: &ListingRequest<'_>) -> FilterCounts
{
    let mut seen = every_item(checklist);
    seen.retain(|item| return request.counts(item));
    return FilterCounts::count(&seen, request.search);
}

impl<'a> Seen<'a>
{
    /// The region it counts in, or the name for what has no place.
    fn region(&self) -> &'a str
    {
        return self.place.map_or(NO_PLACE, |place| return region_name(place.region.as_deref()));
    }
}

/// What is told of the regions beside each other.
pub(super) struct RegionFigures<'a>
{
    pub(super) tallies: RegionTallies<'a>,
    pub(super) open: OpenByRegion<'a>,
    /// The categories of which something has to wait or was missed.
    waiting: BTreeSet<&'a str>,
    /// What is left in each region adds so much to the game's own percentage.
    worth: BTreeMap<&'a str, f64>,
}

impl RegionFigures<'_>
{
    /// What is left in one region, or in all of them, adds so much to the game's own
    /// percentage.
    pub(super) fn worth(&self, region: Option<&str>) -> f64
    {
        return match region
        {
            Some(region) => self.worth.get(region).copied().unwrap_or(0.0),
            None => self.worth.values().sum(),
        };
    }

    /// When what is left of a category can be done, all regions together.
    pub(super) fn when(&self, category: &str) -> When
    {
        let tally = self.tallies.category(category);
        return match self.open.count(None, Some(category))
        {
            _ if tally.done >= tally.total => When::Done,
            0 if self.waiting.contains(category) => When::Later,
            0 => When::Unsaid,
            _ => When::Now,
        };
    }
}

/// The figures of the regions with names of their own, to be kept.
pub(super) struct KeptRegions
{
    tallies: KeptTallies,
    open: BTreeMap<(String, String), usize>,
    waiting: BTreeSet<String>,
    worth: BTreeMap<String, f64>,
}

impl KeptRegions
{
    pub(super) fn of(figures: &RegionFigures<'_>) -> Self
    {
        return Self {
            tallies: KeptTallies::of(&figures.tallies),
            open: figures.open.counts.iter().map(|((region, category), count)| return (((*region).to_string(), (*category).to_string()), *count)).collect(),
            waiting: figures.waiting.iter().map(|category| return (*category).to_string()).collect(),
            worth: figures.worth.iter().map(|(region, worth)| return ((*region).to_string(), *worth)).collect(),
        };
    }

    pub(super) fn told(&self) -> RegionFigures<'_>
    {
        return RegionFigures {
            tallies: self.tallies.told(),
            open: OpenByRegion { counts: self.open.iter().map(|((region, category), count)| return ((region.as_str(), category.as_str()), *count)).collect() },
            waiting: self.waiting.iter().map(String::as_str).collect(),
            worth: self.worth.iter().map(|(region, worth)| return (region.as_str(), *worth)).collect(),
        };
    }
}

/// How many items can be done now, by the region and the category they are in.
#[derive(Default)]
pub(super) struct OpenByRegion<'a>
{
    counts: BTreeMap<(&'a str, &'a str), usize>,
}

impl<'a> OpenByRegion<'a>
{
    fn of(items: impl Iterator<Item = (Option<&'a str>, &'a str)>) -> Self
    {
        let mut open = Self::default();
        for (region, category) in items
        {
            let count = open.counts.entry((region_name(region), category)).or_default();
            *count = count.saturating_add(1);
        }
        return open;
    }

    /// Those of one region or all of them, and of one category or all of them.
    pub(super) fn count(&self, region: Option<&str>, category: Option<&str>) -> usize
    {
        let is_asked = |(of_region, of_category): &(&str, &str)| {
            return region.is_none_or(|region| return region == *of_region) && category.is_none_or(|category| return category == *of_category);
        };
        return self.counts.iter().filter(|(key, _)| return is_asked(key)).map(|(_, count)| return *count).sum();
    }
}

/// What is done in each region, and what can be done there now.
pub(super) fn region_figures(checklist: &Checklist, counted_only: bool) -> RegionFigures<'_>
{
    let mut seen = every_item(checklist);
    seen.retain(|item| return !counted_only || item.is_needed == Some(true));
    // What has no place counts as well, by itself: the whole is what the cards say.
    let placed = || return seen.iter().map(|item| return (Some(item.region()), item));
    let tallies = RegionTallies::told_by(&checklist.report, placed().map(|(region, item)| return (region, item.category_id, item.state)));
    let is_open = |item: &Seen<'_>| {
        return item.state != MarkerState::Done && matches!(item.standing, Some(ItemStanding { availability: Availability::Now { .. }, .. }));
    };
    let open = OpenByRegion::of(placed().filter(|(_, item)| return is_open(item)).map(|(region, item)| return (region, item.category_id)));
    let is_shut = |item: &Seen<'_>| return item.state != MarkerState::Done && item.standing.is_some_and(|standing| return standing.availability.is_shut());
    let waiting = placed().filter(|(_, item)| return is_shut(item)).map(|(_, item)| return item.category_id).collect();
    let mut worth: BTreeMap<&str, f64> = BTreeMap::new();
    for (region, item) in placed()
    {
        *worth.entry(region_name(region)).or_default() += item.worth.map_or(0.0, NextGain::share);
    }
    return RegionFigures { tallies, open, waiting, worth };
}

/// What each of the characters has done of all they can do, in their order.
pub(super) fn character_tallies(checklist: &Checklist, story: &StoryStanding) -> Vec<Tally>
{
    let seen = every_item(checklist);
    let done_by = |name: &str| {
        let theirs = seen.iter().filter(|item| return item.characters.is_empty() || item.characters.contains(&name));
        let tallies = tallies(&checklist.report, theirs.map(|item| return (item.category_id, item.state)));
        return tallies.into_values().fold(Tally::default(), Tally::and);
    };
    return story.characters().iter().map(|name| return done_by(name)).collect();
}

pub(super) fn listed_groups(checklist: &Checklist, request: &ListingRequest<'_>) -> Vec<ItemGroup>
{
    let mut seen = every_item(checklist);
    seen.retain(|item| return request.counts(item));
    return match request.grouping
    {
        ChecklistGrouping::Category => by_category(checklist, request, &seen),
        ChecklistGrouping::Area => by_place(request, &seen, "area", |place| return place.area.as_deref().unwrap_or(NO_AREA)),
        ChecklistGrouping::Region => by_place(request, &seen, "region", |place| return region_name(place.region.as_deref())),
        ChecklistGrouping::Story => match &checklist.report.story
        {
            Some(story) => by_story(&story.parts, request, &seen),
            None => by_category(checklist, request, &seen),
        },
        ChecklistGrouping::Person => match &checklist.report.story
        {
            Some(story) => by_person(story.people(), request, &seen),
            None => by_category(checklist, request, &seen),
        },
        ChecklistGrouping::Nearest =>
        {
            nearest(request, &seen, &format!("Nearest to {}", checklist.from_where()))
        }
    };
}

fn every_item(checklist: &Checklist) -> Vec<Seen<'_>>
{
    let mut seen = Vec::new();
    let tells_needed = checklist.data.progress.tells_needed();
    let story = checklist.report.story.as_ref();
    let categories = checklist.data.progress.categories.iter().zip(&checklist.report.categories);
    for (category_index, (category, report)) in categories.enumerate()
    {
        let needed_items = category.needed_items(report);
        for (index, (item, is_needed)) in category.items.iter().zip(needed_items).enumerate()
        {
            if !category.is_listed(report, &item.id)
            {
                continue;
            }
            seen.push(Seen {
                is_needed: tells_needed.then_some(is_needed),
                worth: checklist.gains.of_item(&category.id, &item.id),
                category_index,
                category_id: &category.id,
                category: &category.name,
                id: &item.id,
                name: &item.name,
                state: match report.item_states.get(index).copied().flatten()
                {
                    Some(true) => MarkerState::Done,
                    Some(false) => MarkerState::Missing,
                    None => MarkerState::Unknown,
                },
                place: checklist.place(category_index, index),
                standing: story.and_then(|story| return story.of(&category.id, &item.id)),
                part: story.and_then(|story| return story.opens_in(&category.id, &item.id)),
                person: story.and_then(|story| return story.giver_of(&category.id, &item.id)),
                characters: story.map(|story| return story.who_can(&category.id, &item.id)).unwrap_or_default(),
            });
        }
    }
    return seen;
}

fn by_category(checklist: &Checklist, request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Vec<ItemGroup>
{
    let tells_needed = checklist.data.progress.tells_needed();
    let gains = checklist.data.progress.game_gains(&checklist.report);
    let mut groups: Vec<ItemGroup> = checklist
        .data
        .progress
        .categories
        .iter()
        .zip(&checklist.report.categories)
        .enumerate()
        .filter_map(|(index, (definition, category))| {
            if request.region.is_some() || request.character.is_some()
            {
                return part_of_category(index, category, request, seen);
            }
            let needed = definition.needed_part(category);
            let mut group = ItemGroup {
                key: category.id.clone(),
                name: category.name.clone(),
                done: category.done,
                total: category.total,
                percent: category.percent,
                left: left_over(category.missing, category.unknown, category.unknown_reason.as_deref()),
                open: OpenNow::of(seen.iter().filter(|item| return item.category_index == index)),
                is_extra: false,
                is_goal: false,
                gain: gains.get(index).copied().flatten(),
                worth: gains.get(index).copied().flatten().map_or(0.0, |gain| return gain.left()),
                category: Some(index),
                region: None,
                kinds: Vec::new(),
                listed_kinds: Vec::new(),
                items: Vec::new(),
                beside: None,
                drawn: usize::MAX,
                note: None,
            };
            match needed
            {
                None if request.counted_only => return None,
                None if tells_needed => group.is_extra = true,
                None => {}
                Some(part) if request.counted_only =>
                {
                    (group.done, group.total, group.percent) = (part.done, part.total, part.percent());
                    group.left = left_for_the_game(&part, &definition.needed_report(category));
                }
                Some(part) => group.left.push_str(&enough_in_words(&part)),
            }
            return Some(group);
        })
        .collect();
    for group in &mut groups
    {
        let of_group: Vec<&Seen<'_>> = seen.iter().filter(|item| return group.category == Some(item.category_index)).collect();
        let listed: Vec<&Seen<'_>> = of_group.iter().copied().filter(|item| return request.lets_through(item) && request.finds(item)).collect();
        group.listed_kinds = kinds_left(&listed);
        group.items = listed.into_iter().map(listed_with_its_area).collect();
        group.beside = left_out(request, &of_group);
    }
    return groups;
}

/// What the filter leaves out of these, when somebody asks for what is left to do or for
/// everything. The other filters and a search pick something, and the rest is no part of it.
fn left_out(request: &ListingRequest<'_>, items: &[&Seen<'_>]) -> Option<Vec<ListedItem>>
{
    let is_whole = request.search.is_empty() && matches!(request.filter, ChecklistFilter::ToDo | ChecklistFilter::All);
    return is_whole.then(|| return items.iter().filter(|item| return !request.lets_through(item)).map(|item| return listed_with_its_area(item)).collect());
}

fn listed_with_its_area(item: &Seen<'_>) -> ListedItem
{
    // A shop called after its district needs no second mention of it.
    let is_named = item.place.and_then(KnownPlace::district).is_some_and(|district| return item.name.contains(district));
    let area = item.place.filter(|_| return !is_named).and_then(KnownPlace::district_in_words);
    return item.listed(area.map(Cow::into_owned).unwrap_or_default());
}

/// An item without what the heading of its list says of all of them.
fn without_the_heading(item: ListedItem, grouping: ChecklistGrouping) -> ListedItem
{
    return match grouping
    {
        ChecklistGrouping::Area => ListedItem { hint: String::new(), ..item },
        ChecklistGrouping::Person => ListedItem { person: None, ..item },
        _ => item,
    };
}

/// A category with only the items that lie in the region of the request;
/// nothing when none of them does.
fn part_of_category(index: usize, category: &CategoryProgress, request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Option<ItemGroup>
{
    let there: Vec<&Seen<'_>> = seen.iter().filter(|item| return item.category_index == index).collect();
    if there.is_empty()
    {
        return None;
    }
    let group = mixed_group(category.id.clone(), category.name.clone(), request, &there);
    let is_extra = there.iter().all(|item| return item.is_needed == Some(false));
    return Some(ItemGroup { category: Some(index), is_extra, items: Vec::new(), ..group });
}

/// `+5.2%` of the game's own percentage; nothing for what is too little to tell.
pub(super) fn worth_in_figures(worth: f64) -> Option<String>
{
    if worth < LEAST_WORTH
    {
        return None;
    }
    let figure = if worth < 1.0 { format!("{worth:.2}") } else { format!("{worth:.1}") };
    // As the lines of the items have it: no zeros at the end.
    return Some(format!("+{}%", figure.trim_end_matches('0').trim_end_matches('.')));
}

/// The items by a name of the place they are at.
fn by_place(request: &ListingRequest<'_>, seen: &[Seen<'_>], kind: &str, name_of: impl Fn(&KnownPlace) -> &str) -> Vec<ItemGroup>
{
    let mut groups: Vec<(String, Vec<&Seen<'_>>)> = Vec::new();
    for item in seen
    {
        let area = match item.place
        {
            None => NO_PLACE,
            Some(place) => name_of(place),
        };
        match groups.iter_mut().find(|(name, _)| return name == area)
        {
            Some((_, items)) => items.push(item),
            None => groups.push((area.to_string(), vec![item])),
        }
    }
    let rank = |name: &str| return (name == NO_PLACE, name == NO_AREA || name == ELSEWHERE);
    groups.sort_by(|(left, _), (right, _)| return rank(left).cmp(&rank(right)).then_with(|| return left.cmp(right)));
    return groups
        .into_iter()
        .map(|(name, items)| {
            let region = main_region(&items).filter(|_| return request.grouping == ChecklistGrouping::Area && name != NO_AREA);
            return ItemGroup { region, ..mixed_group(format!("{kind}:{name}"), name, request, &items) };
        })
        .collect();
}

/// The region that most of these lie in, and of those with as many the first by name.
fn main_region(items: &[&Seen<'_>]) -> Option<String>
{
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for region in items.iter().filter_map(|item| return item.place?.region.as_deref())
    {
        let count = counts.entry(region).or_default();
        *count = count.saturating_add(1);
    }
    let first = counts.into_iter().min_by_key(|(_, count)| return std::cmp::Reverse(*count));
    return first.map(|(region, _)| return region.to_string());
}

/// The items by the part of the story in which each can first be done.
fn by_story(parts: &[PartStanding], request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Vec<ItemGroup>
{
    let mut groups: Vec<ItemGroup> = Vec::new();
    for (index, part) in parts.iter().enumerate()
    {
        let items: Vec<&Seen<'_>> = seen.iter().filter(|item| return item.part == Some(index)).collect();
        let mut group = mixed_group(story_key(&part.id), part.name.clone(), request, &items);
        // A search hides the parts it finds nothing in, and what they say.
        group.note = (request.search.is_empty() || !group.items.is_empty()).then(|| return story_card::part_in_words(part));
        groups.push(group);
    }
    let elsewhere: Vec<&Seen<'_>> = seen.iter().filter(|item| return item.part.is_none()).collect();
    if !elsewhere.is_empty()
    {
        groups.push(mixed_group(story_key(""), NO_PART.to_string(), request, &elsewhere));
    }
    return groups;
}

/// The key of the group with what opens in this part of the story, or in none.
pub(super) fn story_key(part: &str) -> String
{
    return format!("story:{part}");
}

/// What the key of a group begins with that has what one person gives.
const PERSON_KEY: &str = "person:";

/// The items by who gives them, in the order in which the package names them.
fn by_person(people: &[String], request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Vec<ItemGroup>
{
    let given = |person: Option<&str>| return seen.iter().filter(|item| return item.person == person).collect::<Vec<_>>();
    let mut groups: Vec<ItemGroup> = people
        .iter()
        .map(|person| return mixed_group(format!("{PERSON_KEY}{person}"), person.clone(), request, &given(Some(person))))
        .collect();
    groups.push(mixed_group(PERSON_KEY.to_string(), NO_PERSON.to_string(), request, &given(None)));
    return groups;
}

/// A group whose items are of several categories.
fn mixed_group(key: String, name: String, request: &ListingRequest<'_>, items: &[&Seen<'_>]) -> ItemGroup
{
    let count = |state: MarkerState| return items.iter().filter(|item| return item.state == state).count();
    let (done, missing, unknown) = (count(MarkerState::Done), count(MarkerState::Missing), count(MarkerState::Unknown));
    let listed: Vec<&Seen<'_>> = items.iter().copied().filter(|item| return request.lets_through(item) && request.finds(item)).collect();
    return ItemGroup {
        key,
        done,
        total: items.len(),
        percent: f64::from(share_of(done, items.len())) * 100.0,
        left: left_over(missing, unknown, None),
        open: OpenNow::of(items.iter().copied()),
        is_extra: false,
        is_goal: false,
        gain: None,
        worth: items.iter().filter_map(|item| return item.worth).map(NextGain::share).sum(),
        category: None,
        region: None,
        kinds: kinds_left(items),
        listed_kinds: kinds_left(&listed),
        items: listed.iter().map(|item| return without_the_heading(listed_with_its_area(item), request.grouping)).collect(),
        beside: None,
        drawn: usize::MAX,
        note: None,
        name,
    };
}

/// How many of the items that are left can be done now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct OpenNow
{
    pub(super) now: usize,
    /// How many of those the story takes back again.
    in_vain: usize,
    /// How many of them end.
    ending: usize,
    /// How many have to wait or were missed.
    shut: usize,
    /// How many the package says nothing about.
    unsaid: usize,
}

impl OpenNow
{
    fn of<'s>(items: impl Iterator<Item = &'s Seen<'s>>) -> Self
    {
        let mut open = Self::default();
        for standing in items.filter_map(|item| return item.standing)
        {
            match &standing.availability
            {
                Availability::Now { .. } =>
                {
                    open.now = open.now.saturating_add(1);
                    open.in_vain = open.in_vain.saturating_add(usize::from(standing.is_in_vain()));
                    open.ending = open.ending.saturating_add(usize::from(standing.availability.ending().is_some()));
                }
                Availability::Later(_) | Availability::Missed { .. } => open.shut = open.shut.saturating_add(1),
                Availability::Unsaid => open.unsaid = open.unsaid.saturating_add(1),
            }
        }
        return open;
    }

    /// Whether the story takes back all that can be done now.
    pub(super) fn is_in_vain(&self) -> bool
    {
        return self.now > 0 && self.in_vain == self.now;
    }

    /// How many can be done now and stay done.
    pub(super) fn for_good(&self) -> usize
    {
        return self.now.saturating_sub(self.in_vain);
    }

    /// `12 now`, `all now` or `none now`; nothing where the package says nothing.
    pub(super) fn now_in_words(&self) -> Option<String>
    {
        if self.is_in_vain()
        {
            return Some("better later".to_string());
        }
        return match (self.now, self.shut)
        {
            (0, 0) => None,
            (0, _) => Some("none now".to_string()),
            (now, 0) if now > 1 && self.unsaid == 0 => Some("all now".to_string()),
            (now, _) => Some(format!("{now} now")),
        };
    }

    /// `3 end`.
    pub(super) fn ending_in_words(&self) -> Option<String>
    {
        return match self.ending
        {
            0 => None,
            1 => Some("1 ends".to_string()),
            ending => Some(format!("{ending} end")),
        };
    }
}

/// What has no place comes after it in a group of its own.
fn nearest(request: &ListingRequest<'_>, seen: &[Seen<'_>], name: &str) -> Vec<ItemGroup>
{
    let distance_of = |item: &Seen<'_>| return item.place.and_then(|place| return place.distance);
    let wanted: Vec<&Seen<'_>> =
        seen.iter().filter(|item| return request.lets_through(item) && request.finds(item)).collect();
    let mut placed: Vec<(f64, &Seen<'_>)> =
        wanted.iter().filter_map(|item| return Some((distance_of(item)?, *item))).collect();
    // The way to what cannot be done yet is of no use today.
    placed.sort_by(|(left, one), (right, other)| {
        let when = when_of(one.state, one.standing).cmp(&when_of(other.state, other.standing));
        return when.then(left.total_cmp(right));
    });
    let total = placed.len();
    let done = placed.iter().filter(|(_, item)| return item.state == MarkerState::Done).count();
    let items: Vec<ListedItem> = placed
        .into_iter()
        .map(|(_, item)| return listed_with_its_area(item))
        .collect();
    let mut groups = vec![ItemGroup {
        key: NEAREST.to_string(),
        name: name.to_string(),
        done,
        total,
        percent: f64::from(share_of(done, total)) * 100.0,
        left: match total
        {
            total if total > NEAREST_DRAWN => format!("{} of {} listed", thousands(NEAREST_DRAWN), thousands(total)),
            total => counted(total, "item", "items"),
        },
        open: OpenNow::default(),
        is_extra: false,
        is_goal: false,
        gain: None,
        worth: 0.0,
        category: None,
        region: None,
        kinds: Vec::new(),
        listed_kinds: Vec::new(),
        items,
        beside: None,
        drawn: NEAREST_DRAWN,
        note: None,
    }];
    if wanted.iter().any(|item| return distance_of(item).is_none())
    {
        let placeless: Vec<&Seen<'_>> = seen.iter().filter(|item| return distance_of(item).is_none()).collect();
        groups.push(mixed_group(format!("{NEAREST}:"), NO_PLACE.to_string(), request, &placeless));
    }
    return groups;
}

/// What a group still misses, in words.
fn left_over(missing: usize, unknown: usize, unknown_reason: Option<&str>) -> String
{
    if let Some(reason) = unknown_reason
    {
        return plainly(reason);
    }
    return match (missing, unknown)
    {
        (0, 0) => "complete".to_string(),
        (missing, 0) => format!("{missing} missing"),
        (0, unknown) => format!("{unknown} not recorded in the save"),
        (missing, unknown) => format!("{missing} missing, {unknown} not recorded in the save"),
    };
}

/// Behind the figures of a category that the game's own 100% does not need.
pub(super) const EXTRA_CONTENT: &str = "extra content";
/// The same where there is little room.
pub(super) const EXTRA_SHORT: &str = "extra";

/// What the game still needs of a category, in words.
fn left_for_the_game(part: &NeededPart, needed: &CategoryProgress) -> String
{
    let missing = part.total.saturating_sub(part.done);
    return match part.any_of
    {
        _ if missing == 0 => "complete".to_string(),
        Some(any_of) => format!("any {missing} more of {any_of}"),
        None => left_over(needed.missing, needed.unknown, needed.unknown_reason.as_deref()),
    };
}

/// What to add for a category of which some items are enough.
fn enough_in_words(part: &NeededPart) -> String
{
    return match part.any_of
    {
        None => String::new(),
        Some(_) if part.is_complete() => format!(", the game's {} are done", part.total),
        Some(_) => format!(", the game asks for {}", part.total),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::card_sections::{CardSection, Together, card_sections};
    use super::super::super::super::window::CardOrder;
    use crate::capabilities::progress::{Ending, Facts, MissedBy, PartState, Waiting};

    fn seen<'a>(name: &'a str, state: MarkerState, place: Option<&'a KnownPlace>) -> Seen<'a>
    {
        return Seen {
            category_index: 0,
            category_id: "cds",
            category: "CDs",
            id: name,
            name,
            state,
            place,
            is_needed: None,
            worth: None,
            standing: None,
            part: None,
            person: None,
            characters: Vec::new(),
        };
    }

    fn request(grouping: ChecklistGrouping, search: &str) -> ListingRequest<'_>
    {
        return ListingRequest { grouping, filter: ChecklistFilter::ToDo, counted_only: false, region: None, character: None, search };
    }

    #[test]
    fn the_map_opens_on_a_district_or_a_person_and_not_on_what_belongs_nowhere()
    {
        let part = |key: &str| {
            return mixed_group(key.to_string(), String::new(), &request(ChecklistGrouping::Area, ""), &[]).on_the_map();
        };
        assert_eq!(part("area:Docks"), Some(MapPart::District("Docks".to_string())));
        assert_eq!(part("person:Sweet"), Some(MapPart::Person("Sweet".to_string())));
        let nowhere = [format!("area:{NO_PLACE}"), format!("area:{NO_AREA}"), "person:".to_string(), "story:first".to_string(), "tags".to_string()];
        assert!(nowhere.iter().all(|key| return part(key).is_none()));
    }

    #[test]
    fn a_category_says_how_many_are_enough_for_the_game()
    {
        let part = |done: usize, any_of: Option<usize>| return NeededPart { done, total: 25, any_of };
        let report = CategoryProgress {
            id: "jumps".to_string(),
            name: "Jumps".to_string(),
            done: 12,
            missing: 11,
            unknown: 2,
            total: 25,
            percent: 48.0,
            count: None,
            unknown_reason: None,
            not_counted: None,
            missing_items: Vec::new(),
            unknown_items: Vec::new(),
            left_out_items: Vec::new(),
            marked_by_hand: Vec::new(),
            item_states: Vec::new(),
        };
        assert_eq!(left_for_the_game(&part(12, Some(50)), &report), "any 13 more of 50");
        assert_eq!(left_for_the_game(&part(25, Some(50)), &report), "complete");
        assert_eq!(left_for_the_game(&part(12, None), &report), "11 missing, 2 not recorded in the save");
        assert_eq!(enough_in_words(&part(12, None)), "");
        assert_eq!(enough_in_words(&part(12, Some(50))), ", the game asks for 25");
        assert_eq!(enough_in_words(&part(25, Some(50))), ", the game's 25 are done");
    }

    fn known(area: Option<&str>, distance: f64) -> KnownPlace
    {
        return KnownPlace { area: area.map(str::to_string), region: None, beside: None, distance: Some(distance), near: None };
    }

    #[test]
    fn the_nearest_of_a_list_can_stand_first_and_what_has_no_place_last()
    {
        let item = |id: &str, distance: Option<f64>| {
            return ListedItem {
                category_id: "tags".to_string(),
                category: "Tags".to_string(),
                id: id.to_string(),
                name: id.to_string(),
                state: MarkerState::Missing,
                place: distance.map(|distance| return known(None, distance)),
                is_needed: None,
                worth: None,
                hint: String::new(),
                standing: None,
                person: None,
                characters: Vec::new(),
            };
        };
        let group = |items: Vec<ListedItem>| {
            return ItemGroup {
                key: "tags".to_string(),
                name: "Tags".to_string(),
                done: 0,
                total: items.len(),
                percent: 0.0,
                left: String::new(),
                open: OpenNow::default(),
                is_extra: false,
                is_goal: false,
                gain: None,
                worth: 0.0,
                category: None,
                region: None,
                kinds: Vec::new(),
                listed_kinds: Vec::new(),
                beside: None,
                drawn: items.len(),
                items,
                note: None,
            };
        };
        let mut tags = group(vec![item("far", Some(90.0)), item("lost", None), item("near", Some(4.0)), item("nearer", Some(3.0))]);
        assert!(tags.can_stand_by_distance());
        tags.put_nearest_first();
        assert_eq!(tags.items.iter().map(|item| return item.id.as_str()).collect::<Vec<_>>(), ["nearer", "near", "far", "lost"]);
        assert!(!group(vec![item("one", Some(4.0)), item("two", None)]).can_stand_by_distance(), "there is nothing to choose between");
    }

    #[test]
    fn a_category_says_in_words_what_is_left()
    {
        assert_eq!(left_over(0, 0, None), "complete");
        assert_eq!(left_over(4, 0, None), "4 missing");
        assert_eq!(left_over(4, 2, None), "4 missing, 2 not recorded in the save");
        assert_eq!(left_over(0, 9, Some("the save stores only a count")), "the save stores only a count");
    }

    #[test]
    fn items_are_put_together_by_district_and_the_placeless_come_last()
    {
        let (harbour, sea) = (known(Some("Harbour"), 5.0), known(None, 9.0));
        let items = [
            seen("CD 1", MarkerState::Unknown, None),
            seen("CD 2", MarkerState::Missing, Some(&sea)),
            seen("CD 3", MarkerState::Done, Some(&harbour)),
            seen("CD 4", MarkerState::Missing, Some(&harbour)),
        ];
        let groups = by_place(&request(ChecklistGrouping::Area, ""), &items, "area", |place| return place.area.as_deref().unwrap_or(NO_AREA));
        let names: Vec<&str> = groups.iter().map(|group| return group.name.as_str()).collect();
        assert_eq!(names, ["Harbour", NO_AREA, NO_PLACE]);
        let first = groups.first().expect("the harbour");
        assert_eq!((first.done, first.total, first.items.len()), (1, 2, 1));
    }

    #[test]
    fn a_district_lies_in_the_region_that_most_of_it_does()
    {
        let at = |region: Option<&str>| return KnownPlace { region: region.map(str::to_string), ..known(Some("Bridge"), 1.0) };
        let (north, south, sea) = (at(Some("North")), at(Some("South")), at(None));
        let region_of = |places: &[&KnownPlace], grouping: ChecklistGrouping| {
            let items: Vec<Seen<'_>> = places.iter().map(|place| return seen("CD", MarkerState::Missing, Some(place))).collect();
            let groups = by_place(&request(grouping, ""), &items, "area", |place| return place.area.as_deref().unwrap_or(NO_AREA));
            return groups.into_iter().next().and_then(|group| return group.region);
        };
        assert_eq!(region_of(&[&north, &south, &south, &sea], ChecklistGrouping::Area).as_deref(), Some("South"));
        assert_eq!(region_of(&[&south, &north], ChecklistGrouping::Area).as_deref(), Some("North"), "of as many the first by name");
        assert_eq!(region_of(&[&sea], ChecklistGrouping::Area), None);
        assert_eq!(region_of(&[&south], ChecklistGrouping::Region), None, "a region is not in one");
    }

    #[test]
    fn a_region_counts_only_what_lies_in_it()
    {
        let there = |region: Option<&str>| return KnownPlace { region: region.map(str::to_string), ..known(Some("Pier"), 1.0) };
        let (harbour, sea) = (there(Some("Harbour")), there(None));
        let items = [
            seen("CD 1", MarkerState::Done, Some(&harbour)),
            seen("CD 2", MarkerState::Missing, Some(&harbour)),
            seen("CD 3", MarkerState::Missing, Some(&sea)),
            seen("CD 4", MarkerState::Missing, None),
        ];
        let in_region = |region: &'static str| return ListingRequest { region: Some(region), ..request(ChecklistGrouping::Category, "") };
        let counted = |request: ListingRequest<'_>| {
            return items.iter().filter(|item| return request.counts(item)).map(|item| return item.name).collect::<Vec<_>>();
        };
        assert_eq!(counted(in_region("Harbour")), ["CD 1", "CD 2"]);
        assert_eq!(counted(in_region(ELSEWHERE)), ["CD 3"], "what has no place is not elsewhere");
        assert_eq!(counted(request(ChecklistGrouping::Category, "")).len(), 4);
        let regions = by_place(&request(ChecklistGrouping::Region, ""), &items, "region", |place| return region_name(place.region.as_deref()));
        let names: Vec<(&str, usize, usize)> = regions.iter().map(|group| return (group.name.as_str(), group.done, group.total)).collect();
        assert_eq!(names, [("Harbour", 1, 2), (ELSEWHERE, 0, 1), (NO_PLACE, 0, 1)]);
    }

    #[test]
    fn what_is_done_is_known_beside_what_is_left()
    {
        let items = [seen("Tag 1", MarkerState::Missing, None), seen("Tag 2", MarkerState::Done, None)];
        let items: Vec<&Seen<'_>> = items.iter().collect();
        let names = |filter: ChecklistFilter, search: &str| {
            let request = ListingRequest { filter, ..request(ChecklistGrouping::Category, search) };
            return left_out(&request, &items).map(|items| return items.into_iter().map(|item| return item.name).collect::<Vec<_>>());
        };
        assert_eq!(names(ChecklistFilter::ToDo, ""), Some(vec!["Tag 2".to_string()]));
        assert_eq!(names(ChecklistFilter::All, ""), Some(Vec::new()), "nothing is left out");
        assert_eq!(names(ChecklistFilter::ToDo, "tag"), None, "a search picks some of them");
        assert_eq!(names(ChecklistFilter::Now, ""), None);
    }

    #[test]
    fn what_can_be_done_now_is_counted_by_region_and_by_category()
    {
        let open = OpenByRegion::of([(Some("Harbour"), "tags"), (Some("Harbour"), "tags"), (Some("Hills"), "jumps"), (None, "tags")].into_iter());
        assert_eq!(open.count(Some("Harbour"), Some("tags")), 2);
        assert_eq!(open.count(Some("Harbour"), Some("jumps")), 0);
        assert_eq!([open.count(Some("Harbour"), None), open.count(None, Some("tags")), open.count(None, None)], [2, 3, 4]);
        assert_eq!(open.count(Some(region_name(None)), None), 1, "what lies in no region has a column too");
    }

    #[test]
    fn a_list_by_place_waits_for_the_places_and_falls_back_without_them()
    {
        use super::{ChecklistGrouping, grouping_to_show};
        for by_place in [ChecklistGrouping::Area, ChecklistGrouping::Region, ChecklistGrouping::Nearest]
        {
            assert_eq!(grouping_to_show(by_place, true, false), Some(by_place));
            assert_eq!(grouping_to_show(by_place, false, true), None);
            assert_eq!(grouping_to_show(by_place, false, false), Some(ChecklistGrouping::Category));
        }
        assert_eq!(grouping_to_show(ChecklistGrouping::Category, false, true), Some(ChecklistGrouping::Category));
    }

    #[test]
    fn the_nearest_come_first_and_a_search_finds_a_district()
    {
        let (far, near) = (known(Some("Airport"), 900.0), known(Some("Harbour"), 20.0));
        let items = [
            seen("CD 1", MarkerState::Missing, Some(&far)),
            seen("CD 2", MarkerState::Missing, Some(&near)),
            seen("CD 3", MarkerState::Missing, None),
        ];
        let names = |search: &str| {
            let groups = nearest(&request(ChecklistGrouping::Nearest, search), &items, "Nearest");
            return groups.into_iter().flat_map(|group| return group.items).map(|item| return item.name).collect::<Vec<_>>();
        };
        assert_eq!(names(""), ["CD 2", "CD 1", "CD 3"]);
        assert_eq!(names("airport"), ["CD 1"]);
        let groups = |search: &str| {
            let groups = nearest(&request(ChecklistGrouping::Nearest, search), &items, "Nearest");
            return groups.into_iter().map(|group| return (group.name, group.total)).collect::<Vec<_>>();
        };
        assert_eq!(groups(""), [("Nearest".to_string(), 2), (NO_PLACE.to_string(), 1)], "nothing is left out");
        assert_eq!(groups("airport"), [("Nearest".to_string(), 1)]);
    }

    #[test]
    fn what_can_be_done_now_stands_before_what_is_nearer_and_waits()
    {
        let (far, near) = (known(Some("Airport"), 900.0), known(Some("Harbour"), 20.0));
        let waiting = Waiting { after: vec!["The Bridge".to_string()], away: 1, missions: 1, from: None, ends: None, only_without: false };
        let (now, later) = (standing(Availability::Now { ends: None }), standing(Availability::Later(waiting)));
        let items = [
            Seen { standing: Some(&later), ..seen("Quay", MarkerState::Missing, Some(&near)) },
            Seen { standing: Some(&now), ..seen("Runway", MarkerState::Missing, Some(&far)) },
            Seen { standing: Some(&now), ..seen("Pier", MarkerState::Missing, Some(&near)) },
        ];
        let groups = nearest(&request(ChecklistGrouping::Nearest, ""), &items, "Nearest");
        let names: Vec<&str> = groups.iter().flat_map(|group| return &group.items).map(|item| return item.name.as_str()).collect();
        assert_eq!(names, ["Pier", "Runway", "Quay"]);
    }

    #[test]
    fn what_a_person_gives_stands_together_and_is_found_by_their_name()
    {
        let given = |name: &'static str, person: Option<&'static str>| {
            return Seen { person, ..seen(name, MarkerState::Missing, None) };
        };
        let items = [given("Bridge", Some("Ann")), given("Harbour", None), given("Tower", Some("Bea")), given("Quay", Some("Ann"))];
        let people = ["Bea".to_string(), "Ann".to_string()];
        let grouped = |search: &str| {
            let groups = by_person(&people, &request(ChecklistGrouping::Person, search), &items);
            let named = |group: ItemGroup| return (group.name, group.items.into_iter().map(|item| return item.name).collect::<Vec<_>>());
            return groups.into_iter().map(named).filter(|(_, items)| return !items.is_empty()).collect::<Vec<_>>();
        };
        let owned = |name: &str, items: &[&str]| return (name.to_string(), items.iter().map(|item| return (*item).to_string()).collect());
        assert_eq!(grouped(""), [owned("Bea", &["Tower"]), owned("Ann", &["Bridge", "Quay"]), owned(NO_PERSON, &["Harbour"])]);
        assert_eq!(grouped("ann"), [owned("Ann", &["Bridge", "Quay"])]);
    }

    fn standing(availability: Availability) -> ItemStanding
    {
        return ItemStanding { availability, facts: Facts::default(), name: String::new(), category: String::new() };
    }

    fn ending() -> Ending
    {
        return Ending {
            key: "missions/bridge".to_string(),
            name: "The Bridge".to_string(),
            decided_in: None,
            away: 1,
            missions: 1,
            at_any_time: false,
            again_after: Vec::new(),
            takes_back: false,
            then: None,
        };
    }

    #[test]
    fn what_the_story_allows_can_be_listed_by_itself_and_by_part()
    {
        let open = standing(Availability::Now { ends: None });
        let ends = standing(Availability::Now { ends: Some(ending()) });
        let missed = standing(Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) });
        let mut items = [
            seen("Done", MarkerState::Done, None),
            seen("Open", MarkerState::Missing, None),
            seen("Ends", MarkerState::Missing, None),
            seen("Missed", MarkerState::Missing, None),
            seen("Untold", MarkerState::Missing, None),
        ];
        for (item, (standing, part)) in items.iter_mut().zip([(None, 0), (Some(&open), 0), (Some(&ends), 1), (Some(&missed), 1)])
        {
            (item.standing, item.part) = (standing, Some(part));
        }
        let parts = ["The island", "The mainland"].map(|name| {
            return PartStanding { id: name.to_string(), name: name.to_string(), state: PartState::Current, done: 1, total: 2, next: Vec::new() };
        });
        let listed = |filter: ChecklistFilter, search: &str| {
            let request = ListingRequest { filter, ..request(ChecklistGrouping::Story, search) };
            let groups = by_story(&parts, &request, &items);
            assert_eq!(groups.iter().map(|group| return group.total).sum::<usize>(), items.len(), "every item is in one group");
            let names = |group: &ItemGroup| return group.items.iter().map(|item| return item.name.clone()).collect::<Vec<_>>().join(" ");
            return groups.iter().map(names).collect::<Vec<String>>();
        };
        let counts = FilterCounts::count(&items, "");
        assert_eq!(counts, FilterCounts { to_do: 4, now: 3, ending: 1, missed: 1, all: 5, done: 1 });
        assert_eq!(FilterCounts::count(&items, "ends").of(ChecklistFilter::ToDo), 1, "a search narrows the counts");
        assert_eq!(listed(ChecklistFilter::Now, ""), ["Open", "Ends", "Untold"]);
        assert_eq!(listed(ChecklistFilter::Ending, ""), ["", "Ends", ""]);
        assert_eq!(listed(ChecklistFilter::Missed, ""), ["", "Missed", ""]);
        let groups = by_story(&parts, &request(ChecklistGrouping::Story, "missed"), &items);
        let told: Vec<bool> = groups.iter().map(|group| return group.note.is_some()).collect();
        assert_eq!(told, [false, true, false], "a part without a hit is not in the way");
        let left: Vec<String> = groups.iter().map(ItemGroup::left_in_words).collect();
        assert_eq!(left, ["1 missing, 1 now", "2 missing, 1 now, 1 ends", "1 missing"]);
    }

    #[test]
    fn the_kinds_with_something_to_do_now_come_first()
    {
        let open = standing(Availability::Now { ends: None });
        let missed = standing(Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) });
        let told = [(0, Some(&missed)), (0, Some(&missed)), (1, Some(&missed)), (1, Some(&open)), (2, None)];
        let mut items: Vec<Seen<'_>> = told
            .into_iter()
            .map(|(category_index, standing)| return Seen { category_index, standing, ..seen("Item", MarkerState::Missing, None) })
            .collect();
        items.push(Seen { category_index: 3, standing: Some(&open), ..seen("Item", MarkerState::Done, None) });
        let kinds = kinds_left(&items.iter().collect::<Vec<_>>());
        let told: Vec<_> = kinds.iter().map(|kind| return (kind.category, kind.left, kind.now, kind.is_later())).collect();
        assert_eq!(told, [(1, 2, 1, false), (0, 2, 0, true), (2, 1, 0, false)], "what nothing is said of is not called later");
    }

    #[test]
    fn a_list_goes_by_what_it_lists_and_its_card_by_all_that_is_left()
    {
        let open = standing(Availability::Now { ends: None });
        let missed = standing(Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) });
        let items = [
            Seen { standing: Some(&open), ..seen("Tower", MarkerState::Missing, None) },
            Seen { standing: Some(&missed), ..seen("Quay", MarkerState::Missing, None) },
            seen("Pier", MarkerState::Done, None),
        ];
        let when = |search: &str, filter: ChecklistFilter| {
            let request = ListingRequest { filter, ..request(ChecklistGrouping::Category, search) };
            let group = mixed_group("cds".to_string(), "CDs".to_string(), &request, &items.iter().collect::<Vec<_>>());
            return (group.when(), group.when_listed());
        };
        assert_eq!(when("", ChecklistFilter::ToDo), (When::Now, When::Now));
        assert_eq!(when("quay", ChecklistFilter::ToDo), (When::Now, When::Later), "nothing that is found can be done now");
        assert_eq!(when("", ChecklistFilter::Done), (When::Now, When::Done));
        assert_eq!(when("nowhere", ChecklistFilter::Done), (When::Now, When::Now), "an empty list is not a complete one");

        let left = |items: &[&Seen<'_>]| return mixed_group("cds".to_string(), "CDs".to_string(), &request(ChecklistGrouping::Category, ""), items).when();
        let [tower, quay, pier] = &items;
        assert_eq!([left(&[quay, pier]), left(&[pier])], [When::Later, When::Done]);
        let untold = seen("Untold", MarkerState::Missing, None);
        assert_eq!(left(&[&untold, pier]), When::Unsaid, "a game without a story tells nothing of waiting");
        assert_eq!(left(&[tower, quay, &untold]), When::Now);
    }

    #[test]
    fn what_the_story_takes_back_is_better_done_later()
    {
        let open = standing(Availability::Now { ends: None });
        let in_vain = standing(Availability::Now { ends: Some(Ending { again_after: vec!["The Quay".to_string()], takes_back: true, ..ending() }) });
        let group_of = |standings: [&ItemStanding; 2]| {
            let items = standings.map(|told| return Seen { standing: Some(told), ..seen("Item", MarkerState::Missing, None) });
            return mixed_group("cds".to_string(), "CDs".to_string(), &request(ChecklistGrouping::Category, ""), &items.iter().collect::<Vec<_>>());
        };
        let all = group_of([&in_vain, &in_vain]);
        assert_eq!((all.taken_back_by(), all.open.for_good()), (Some("The Bridge"), 0));
        assert_eq!(all.left_in_words(), "2 missing, better later");
        let some = group_of([&open, &in_vain]);
        assert_eq!((some.taken_back_by(), some.open.for_good()), (None, 1), "there is something to do that stays done");
        assert_eq!(some.left_in_words(), "2 missing, all now");
    }

    #[test]
    fn what_ends_after_a_pause_is_listed_and_counted_as_ending()
    {
        let pause = |then: Option<Box<Ending>>| {
            return standing(Availability::Now { ends: Some(Ending { again_after: vec!["The Quay".to_string()], then, ..ending() }) });
        };
        let (kept, lost) = (pause(None), pause(Some(Box::new(ending()))));
        let items = [&kept, &lost].map(|told| return Seen { standing: Some(told), ..seen("Item", MarkerState::Missing, None) });
        assert_eq!(FilterCounts::count(&items, "").of(ChecklistFilter::Ending), 1);
        let group = mixed_group("cds".to_string(), "CDs".to_string(), &request(ChecklistGrouping::Category, ""), &items.iter().collect::<Vec<_>>());
        assert_eq!(group.left_in_words(), "2 missing, all now, 1 ends", "the card, the filter and the list agree");
    }

    #[test]
    fn many_cards_stand_by_what_is_left_there_and_few_as_they_are()
    {
        let [done, here, there] = ["Aldea", "Bay", "Creek"].map(|area| return known(Some(area), 1.0));
        let open = standing(Availability::Now { ends: None });
        let missed = standing(Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) });
        let mut items = [
            seen("finished", MarkerState::Done, Some(&done)),
            seen("missed", MarkerState::Missing, Some(&here)),
            seen("open", MarkerState::Missing, Some(&there)),
            seen("untold", MarkerState::Missing, None),
        ];
        for (item, told) in items.iter_mut().zip([None, Some(&missed), Some(&open), None])
        {
            item.standing = told;
        }
        let name_of = |place: &KnownPlace| return place.area.clone().unwrap_or_default();
        let names = ["Aldea", "Bay", "Creek"];
        let groups = by_place(&request(ChecklistGrouping::Area, ""), &items, "district", |place| {
            return names.into_iter().find(|name| return *name == name_of(place)).unwrap_or(NO_AREA);
        });
        let told = |columns: usize, together: Together| {
            let sections = card_sections(groups.iter().collect(), columns, together, CardOrder::Game);
            let in_words = |section: &CardSection<'_>| {
                let cards = section.groups.iter().map(|group| return group.name.clone()).collect::<Vec<_>>().join(", ");
                return section.head.as_ref().map_or_else(|| return cards.clone(), |head| return format!("{}: {cards}", head.hint().name));
            };
            return sections.iter().map(in_words).collect::<Vec<String>>();
        };
        let as_they_are = format!("Aldea, Bay, Creek, {NO_PLACE}");
        assert_eq!(told(1, Together::ByStanding), ["Something to do now: Creek", "Nothing to do yet: Bay", &format!("Something left: {NO_PLACE}"), "Complete: Aldea"]);
        assert_eq!(told(1, Together::AsTheyAre), [as_they_are.as_str()], "the story keeps its order");
        assert_eq!(told(2, Together::ByStanding), [as_they_are.as_str()], "two rows are seen at a glance");
    }

    #[test]
    fn a_file_gets_every_item_and_the_window_the_nearest()
    {
        let place = known(None, 5.0);
        let items: Vec<Seen<'_>> = (0..250).map(|_| return seen("CD", MarkerState::Missing, Some(&place))).collect();
        let groups = nearest(&request(ChecklistGrouping::Nearest, ""), &items, "Nearest");
        let group = groups.first().expect("the list");
        assert_eq!((group.exported().items.len(), group.drawn, group.left.as_str()), (250, 200, "200 of 250 listed"));
    }
}
