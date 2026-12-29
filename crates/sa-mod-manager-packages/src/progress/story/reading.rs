//! What a save says about the windows of a story: which are open, which are
//! still to come and by which way, and which have closed.

use crate::prelude::*;
use super::{EventStates, Facts, Need, Story, StoryEvent, Window};
use super::standing::{Availability, Ending, MissedBy, Waiting};
use super::words::{quote, quoted};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// One item of the checklist as the save has it.
pub(super) struct KnownItem<'a>
{
    pub(super) name: &'a str,
    pub(super) category: &'a str,
    pub(super) done: Option<bool>,
}

/// A category of which the save keeps only how many items are done.
#[derive(Clone, Copy)]
pub(super) struct CountedCategory
{
    pub(super) done: usize,
    pub(super) total: usize,
}

/// What has to be done before something can be done.
#[derive(Clone, Default)]
struct Way<'a>
{
    /// The shortest way there, by the keys of its items.
    steps: BTreeSet<&'a str>,
    /// The items that every way there goes through.
    musts: BTreeSet<&'a str>,
    /// Items of which the save tells only the number.
    counted: usize,
}

impl<'a> Way<'a>
{
    fn length(&self) -> usize
    {
        return self.steps.len().saturating_add(self.counted);
    }

    fn join(&mut self, other: &Way<'a>)
    {
        self.steps.extend(&other.steps);
        self.musts.extend(&other.musts);
        self.counted = self.counted.max(other.counted);
    }

    /// The way that goes through `key` as well.
    fn through(&self, key: &'a str) -> Way<'a>
    {
        let mut way = self.clone();
        way.steps.insert(key);
        way.musts.insert(key);
        return way;
    }
}

enum WindowState<'a>
{
    Open,
    Later,
    Closed(&'a str),
    Unsaid,
}

/// What stands between the save and a need.
struct Tally<'a>
{
    /// How many of the items the save lists have to be done.
    wanted: usize,
    /// How many of the need's items the save lists.
    listed: usize,
    done: usize,
    unsaid: usize,
    left: Vec<&'a str>,
    /// Open items of the categories that are only counted.
    left_counted: usize,
}

/// What closes a window.
struct Closing<'a>
{
    key: &'a str,
    /// The mission that decides it, when it is an event.
    decided_in: Option<&'a str>,
    ending: Ending,
}

/// So many answers that depend on where the question came from are worked out
/// again; a file whose rules wait for each other in circles could ask for ever.
const UNCERTAIN_AT_MOST: usize = 20_000;

pub(super) struct StoryReading<'a>
{
    pub(super) story: &'a Story,
    pub(super) events: &'a EventStates,
    /// The items this save's checklist lists, by their key.
    pub(super) items: Rc<BTreeMap<String, KnownItem<'a>>>,
    /// By category id.
    counted: Rc<BTreeMap<&'a str, CountedCategory>>,
    /// What is taken as done although the save says that it is not.
    supposed: BTreeSet<&'a str>,
    /// `None` for what can no longer be done.
    ways: RefCell<BTreeMap<&'a str, Option<Rc<Way<'a>>>>>,
    /// The items whose way is being looked for, with their place in the row.
    resolving: RefCell<BTreeMap<&'a str, usize>>,
    /// The first in that row to which a way came back.
    came_back_to: Cell<usize>,
    uncertain: Cell<usize>,
    /// The story as it is after something has closed windows.
    futures: RefCell<BTreeMap<&'a str, Rc<StoryReading<'a>>>>,
}

impl<'a> StoryReading<'a>
{
    pub(super) fn new(
        story: &'a Story,
        events: &'a EventStates,
        items: BTreeMap<String, KnownItem<'a>>,
        counted: BTreeMap<&'a str, CountedCategory>,
    ) -> Self
    {
        return Self::supposing(story, events, Rc::new(items), Rc::new(counted), BTreeSet::new());
    }

    fn supposing(
        story: &'a Story,
        events: &'a EventStates,
        items: Rc<BTreeMap<String, KnownItem<'a>>>,
        counted: Rc<BTreeMap<&'a str, CountedCategory>>,
        supposed: BTreeSet<&'a str>,
    ) -> Self
    {
        return Self {
            story,
            events,
            items,
            counted,
            supposed,
            ways: RefCell::new(BTreeMap::new()),
            resolving: RefCell::new(BTreeMap::new()),
            came_back_to: Cell::new(usize::MAX),
            uncertain: Cell::new(0),
            futures: RefCell::new(BTreeMap::new()),
        };
    }

    /// The story once `closer` has happened, by the shortest way to it.
    fn once_happened(&self, closer: &'a str) -> Rc<StoryReading<'a>>
    {
        if let Some(future) = self.futures.borrow().get(closer)
        {
            return future.clone();
        }
        let mut supposed = self.supposed.clone();
        supposed.insert(closer);
        if let Some(way) = self.way_to(closer)
        {
            supposed.extend(&way.steps);
        }
        let future = Self::supposing(self.story, self.events, self.items.clone(), self.counted.clone(), supposed);
        let future = Rc::new(future);
        self.futures.borrow_mut().insert(closer, future.clone());
        return future;
    }

    /// Whether something is done, or `None` when the save does not say. What
    /// this save's checklist does not list stands in nobody's way.
    fn is_done(&self, key: &str) -> Option<bool>
    {
        if self.supposed.contains(key)
        {
            return Some(true);
        }
        if let Some(event) = self.events.get(key)
        {
            return *event;
        }
        return self.items.get(key).map_or(Some(true), |item| return item.done);
    }

    fn is_listed(&self, key: &str) -> bool
    {
        return self.events.contains_key(key) || self.items.contains_key(key);
    }

    /// When an item that is not done can be done.
    pub(super) fn availability(&self, key: &'a str) -> (Availability, Facts)
    {
        let mut open: Vec<(Option<Closing<'a>>, &'a Window)> = Vec::new();
        let mut later: Vec<(Way<'a>, &'a Window)> = Vec::new();
        let mut unsaid = None;
        let mut missed = None;
        for window in self.story.windows_of(key)
        {
            match self.window_state(window)
            {
                WindowState::Open => open.push((self.closing(window, key), window)),
                WindowState::Closed(by) => missed = Some((MissedBy::Ended(self.name(by)), window)),
                WindowState::Unsaid => unsaid = unsaid.or(Some(window)),
                WindowState::Later => match self.way_into(window)
                {
                    Some(way) => later.push((way, window)),
                    None => missed = Some((self.never(window), window)),
                },
            }
        }
        later.sort_by_key(|(way, _)| return way.length());
        // It lasts as long as the window that is open longest.
        let lasting = open.into_iter().max_by_key(|(closing, _)| {
            return match closing
            {
                None => (1, 0),
                Some(closing) if closing.ending.at_any_time => (0, usize::MAX),
                Some(closing) => (0, closing.ending.away),
            };
        });
        if let Some((closing, window)) = lasting
        {
            let ends = closing.map(|closing| return self.with_what_follows(closing, &later, key));
            return (Availability::Now { ends }, self.facts(window));
        }
        if let Some(window) = unsaid
        {
            return (Availability::Unsaid, self.facts(window));
        }
        if let Some(((way, window), after_that)) = later.split_first()
        {
            return (Availability::Later(self.waiting(window, way, after_that, key)), self.facts(window));
        }
        return match missed
        {
            Some((by, window)) => (Availability::Missed { by }, self.facts(window)),
            None => (Availability::Unsaid, Facts::default()),
        };
    }

    /// What the package says about the items of a window at this point: a risk
    /// that has passed is not told any more.
    fn facts(&self, window: &'a Window) -> Facts
    {
        let risk = window.risk.as_ref().filter(|risk| {
            return risk.until.as_deref().is_none_or(|end| return self.is_listed(end) && self.is_done(end) != Some(true));
        });
        let risk_passes = risk.is_some_and(|risk| return risk.until.is_some());
        let risk = risk.map(|risk| {
            return match &risk.until
            {
                None => risk.text.clone(),
                Some(end) => format!("{}, until {}", risk.text, quote(&self.name(end))),
            };
        });
        return Facts { risk, risk_passes, ..window.facts.clone() };
    }

    /// What closes a window, and when the item can be done again after it:
    /// `later` are the windows that open after this one, the nearest first.
    fn with_what_follows(&self, closing: Closing<'a>, later: &[(Way<'a>, &'a Window)], item: &'a str) -> Ending
    {
        let mut ending = closing.ending;
        if later.is_empty()
        {
            return ending;
        }
        let future = self.once_happened(closing.key);
        let mut windows = later.iter();
        if let Some((_, window)) = windows.find(|(_, window)| return future.can_open(window))
        {
            ending.again_after = self.missing_in_words(window);
            let then = self.closing(window, item);
            ending.then = then.map(|closing| return Box::new(self.with_what_follows(closing, windows.as_slice(), item)));
        }
        return ending;
    }

    fn can_open(&self, window: &'a Window) -> bool
    {
        return match self.window_state(window)
        {
            WindowState::Open | WindowState::Unsaid => true,
            WindowState::Later => self.way_into(window).is_some(),
            WindowState::Closed(_) => false,
        };
    }

    /// Whether no window of an item has been open yet.
    pub(super) fn could_not_open(&self, key: &str) -> bool
    {
        let mut windows = self.story.windows_of(key).peekable();
        return windows.peek().is_some() && windows.all(|window| return matches!(self.window_state(window), WindowState::Later));
    }

    fn window_state(&self, window: &'a Window) -> WindowState<'a>
    {
        let closers = window.until.iter().filter(|key| return self.is_listed(key));
        let mut may_be_closed = false;
        for closer in closers
        {
            match self.is_done(closer)
            {
                Some(true) => return WindowState::Closed(closer),
                Some(false) =>
                {}
                None => may_be_closed = true,
            }
        }
        let mut met = window.after.iter().map(|need| return self.is_met(need)).collect::<Vec<_>>();
        if !window.after_any.is_empty()
        {
            let any: Vec<Option<bool>> = window.after_any.iter().map(|need| return self.is_met(need)).collect();
            met.push(if any.contains(&Some(true)) { Some(true) } else if any.contains(&None) { None } else { Some(false) });
        }
        if met.contains(&Some(false))
        {
            return WindowState::Later;
        }
        if may_be_closed || met.contains(&None)
        {
            return WindowState::Unsaid;
        }
        return WindowState::Open;
    }

    fn is_met(&self, need: &'a Need) -> Option<bool>
    {
        let tally = self.tally(need);
        if tally.done >= tally.wanted
        {
            return Some(true);
        }
        return if tally.done.saturating_add(tally.unsaid) >= tally.wanted { None } else { Some(false) };
    }

    /// What this save's checklist does not list is not asked for.
    fn tally(&self, need: &'a Need) -> Tally<'a>
    {
        let listed: Vec<&'a str> = need.of.iter().map(String::as_str).filter(|key| return self.is_listed(key)).collect();
        let mut tally = Tally {
            wanted: need.done.min(listed.len()),
            listed: listed.len(),
            done: 0,
            unsaid: 0,
            left: Vec::new(),
            left_counted: 0,
        };
        let mut only_counted: BTreeMap<&str, usize> = BTreeMap::new();
        for key in listed
        {
            match self.is_done(key)
            {
                Some(true) => tally.done = tally.done.saturating_add(1),
                Some(false) => tally.left.push(key),
                None =>
                {
                    let asked = only_counted.entry(category_of(key)).or_default();
                    *asked = asked.saturating_add(1);
                }
            }
        }
        for (category, asked) in only_counted
        {
            match self.counted.get(category)
            {
                Some(count) if count.total == asked =>
                {
                    tally.done = tally.done.saturating_add(count.done);
                    tally.left_counted = tally.left_counted.saturating_add(count.total.saturating_sub(count.done));
                }
                _ => tally.unsaid = tally.unsaid.saturating_add(asked),
            }
        }
        return tally;
    }

    /// What has to be done before `key` can be done; nothing when it no longer can.
    fn way_to(&self, key: &'a str) -> Option<Rc<Way<'a>>>
    {
        if let Some(way) = self.ways.borrow().get(key)
        {
            return way.clone();
        }
        // Whatever waits for itself cannot be reached that way.
        let place = self.resolving.borrow().get(key).copied();
        if let Some(place) = place
        {
            self.came_back_to.set(self.came_back_to.get().min(place));
            return None;
        }
        let place = self.resolving.borrow().len();
        self.resolving.borrow_mut().insert(key, place);
        let before = self.came_back_to.replace(usize::MAX);
        let way = match self.story.event(key)
        {
            Some(event) if event.decided_in.is_empty() => Some(Way::default()),
            Some(event) => self.deciding(event).map(|(_, way)| return way),
            None => self.way_through_windows(key),
        }
        .map(Rc::new);
        self.resolving.borrow_mut().remove(key);
        let came_back_to = self.came_back_to.get();
        // An answer that left out an item further up the row holds only there.
        if came_back_to >= place
        {
            self.came_back_to.set(before);
        }
        else
        {
            self.came_back_to.set(before.min(came_back_to));
            self.uncertain.set(self.uncertain.get().saturating_add(1));
            if self.uncertain.get() < UNCERTAIN_AT_MOST
            {
                return way;
            }
        }
        self.ways.borrow_mut().insert(key, way.clone());
        return way;
    }

    /// Everything that has to be done before an item can be done, on the shortest way; none
    /// where the save tells only the number of some of it, or where there is no way.
    pub(super) fn steps_to(&self, key: &'a str) -> Option<BTreeSet<&'a str>>
    {
        let way = self.way_to(key)?;
        return (way.counted == 0).then(|| return way.steps.clone());
    }

    /// The mission through which the shortest way to an event goes, of those
    /// that decide it, and that way.
    fn deciding(&self, event: &'a StoryEvent) -> Option<(&'a str, Way<'a>)>
    {
        return event
            .decided_in
            .iter()
            .map(String::as_str)
            .filter(|key| return self.is_listed(key) && self.is_done(key) != Some(true))
            .filter_map(|key| return self.way_to(key).map(|way| return (key, way.through(key))))
            .min_by_key(|(_, way)| return way.length());
    }

    fn way_through_windows(&self, key: &'a str) -> Option<Way<'a>>
    {
        let mut has_window = false;
        let mut ways = Vec::new();
        for window in self.story.windows_of(key)
        {
            has_window = true;
            if !matches!(self.window_state(window), WindowState::Closed(_))
            {
                ways.extend(self.way_into(window));
            }
        }
        if !has_window
        {
            return Some(Way::default());
        }
        let mut musts: Option<BTreeSet<&'a str>> = None;
        for way in &ways
        {
            musts = Some(match musts
            {
                Some(musts) => musts.intersection(&way.musts).copied().collect(),
                None => way.musts.clone(),
            });
        }
        let mut shortest = ways.into_iter().min_by_key(Way::length)?;
        shortest.musts = musts.unwrap_or_default();
        return Some(shortest);
    }

    /// What has to be done before a window opens; nothing when it never will.
    fn way_into(&self, window: &'a Window) -> Option<Way<'a>>
    {
        let mut way = Way::default();
        for need in &window.after
        {
            way.join(&self.way_to_need(need)?);
        }
        if !window.after_any.is_empty()
        {
            let mut any = window.after_any.iter().filter_map(|need| return self.way_to_need(need)).min_by_key(Way::length)?;
            if window.after_any.len() > 1
            {
                any.musts.clear();
            }
            way.join(&any);
        }
        return Some(way);
    }

    fn way_to_need(&self, need: &'a Need) -> Option<Way<'a>>
    {
        let tally = self.tally(need);
        let mut way = Way::default();
        let missing = tally.wanted.saturating_sub(tally.done).saturating_sub(tally.unsaid);
        if missing == 0
        {
            return Some(way);
        }
        let mut ways: Vec<Way<'a>> =
            tally.left.iter().filter_map(|key| return self.way_to(key).map(|way| return step_to(self, &way, key))).collect();
        let possible = ways.len().saturating_add(tally.left_counted);
        if possible < missing
        {
            return None;
        }
        ways.sort_by_key(Way::length);
        let has_choice = possible > missing;
        let mut chosen = 0usize;
        for step in ways.into_iter().take(missing)
        {
            way.join(&step);
            chosen = chosen.saturating_add(1);
        }
        if has_choice
        {
            way.musts.clear();
        }
        way.counted = way.counted.max(missing.saturating_sub(chosen));
        return Some(way);
    }

    /// What closes a window first. Nothing does while the closer needs the item
    /// itself, or can no longer happen.
    fn closing(&self, window: &'a Window, item: &str) -> Option<Closing<'a>>
    {
        return window
            .until
            .iter()
            .map(String::as_str)
            .filter(|closer| return self.is_listed(closer))
            .filter_map(|closer| {
                let way = self.way_to(closer)?;
                if way.musts.contains(item) || closer == item
                {
                    return None;
                }
                let event = self.story.event(closer);
                let decided_in = event.and_then(|event| return self.deciding(event)).map(|(mission, _)| return mission);
                // The mission that decides an event is played, not gone through.
                let steps = way.steps.iter().filter(|key| return Some(**key) != decided_in);
                let ending = Ending {
                    key: closer.to_string(),
                    name: self.name(closer),
                    decided_in: decided_in.map(|key| return self.name(key)),
                    away: way.length().saturating_sub(usize::from(decided_in.is_some())),
                    missions: steps.filter(|key| return self.story.is_mission(key)).count(),
                    at_any_time: event.is_some_and(|event| return event.decided_in.is_empty()),
                    again_after: Vec::new(),
                    takes_back: window.is_taken_back,
                    then: None,
                };
                return Some(Closing { key: closer, decided_in, ending });
            })
            .min_by_key(|closing| return (closing.ending.at_any_time, closing.ending.away));
    }

    fn waiting(&self, window: &'a Window, way: &Way<'a>, after_that: &[(Way<'a>, &'a Window)], item: &'a str) -> Waiting
    {
        let closing = self.closing(window, item);
        let is_past = closing.as_ref().and_then(|closing| return closing.decided_in).is_some_and(|key| return way.steps.contains(key));
        return Waiting {
            after: self.missing_in_words(window),
            from: None,
            away: way.length(),
            missions: way.steps.iter().filter(|key| return self.story.is_mission(key)).count(),
            ends: closing.map(|closing| return Box::new(self.with_what_follows(closing, after_that, item))),
            only_without: is_past,
        };
    }

    /// The names of what still has to be done before a window opens, first what is
    /// the furthest away. What another need asks for anyway is left out: the one
    /// mission right before says it all.
    fn missing_in_words(&self, window: &'a Window) -> Vec<String>
    {
        let unmet: Vec<(&'a Need, Way<'a>)> = window
            .after
            .iter()
            .filter(|need| return self.is_met(need) != Some(true))
            .map(|need| return (need, self.way_to_need(need).unwrap_or_default()))
            .collect();
        let is_asked_for = |need: &'a Need, way: &Way<'a>| {
            return unmet.iter().any(|(_, other)| return other.length() > way.length() && self.is_on_the_way(need, other));
        };
        let mut told: Vec<&(&'a Need, Way<'a>)> = unmet.iter().filter(|(need, way)| return !is_asked_for(need, way)).collect();
        told.sort_by_key(|(_, way)| return std::cmp::Reverse(way.length()));
        let mut after: Vec<String> = told.into_iter().flat_map(|(need, _)| return self.need_in_words(need)).collect();
        if !window.after_any.iter().any(|need| return self.is_met(need) == Some(true))
        {
            let any: Vec<String> =
                window.after_any.iter().flat_map(|need| return self.need_in_words(need)).map(|name| return quote(&name)).collect();
            if !any.is_empty()
            {
                after.push(any.join(" or "));
            }
        }
        return after;
    }

    /// Whether nobody can go this way without doing all that the need asks for.
    fn is_on_the_way(&self, need: &'a Need, way: &Way<'a>) -> bool
    {
        let tally = self.tally(need);
        return tally.left_counted == 0 && !tally.left.is_empty() && tally.left.iter().all(|key| return way.musts.contains(key));
    }

    /// Why a window can no longer open: the first need that cannot be met.
    fn never(&self, window: &'a Window) -> MissedBy
    {
        let unmet = window.after.iter().chain(&window.after_any).find(|need| return self.way_to_need(need).is_none());
        let gone = unmet.and_then(|need| {
            return need.of.iter().find(|key| return self.is_done(key) == Some(false) && self.way_to(key).is_none());
        });
        return MissedBy::Lost(gone.map_or_else(String::new, |key| return self.name(key)));
    }

    /// The names of what a need still asks for.
    fn need_in_words(&self, need: &'a Need) -> Vec<String>
    {
        let tally = self.tally(need);
        let names: Vec<String> = tally.left.iter().map(|key| return self.name(key)).collect();
        if tally.left_counted == 0 && names.len() <= NAMED_AT_MOST
        {
            let missing = tally.wanted.saturating_sub(tally.done);
            if missing >= names.len()
            {
                return names;
            }
            let how_many = if missing == 1 { "one".to_string() } else { missing.to_string() };
            return vec![format!("{how_many} of {}", quoted(&names))];
        }
        let how_many =
            if tally.wanted == tally.listed { format!("all {}", tally.listed) } else { format!("{} of {}", tally.wanted, tally.listed) };
        let mut categories: Vec<&str> =
            need.of.iter().filter_map(|key| return self.items.get(key)).map(|item| return item.category).collect();
        categories.dedup();
        if categories.is_empty()
        {
            return vec![format!("{how_many} of {}", quoted(&names))];
        }
        let of: Vec<String> = categories.into_iter().map(quote).collect();
        return vec![format!("{how_many} in {}", of.join(" and "))];
    }

    pub(super) fn name(&self, key: &str) -> String
    {
        if let Some(event) = self.story.event(key)
        {
            return event.name.clone();
        }
        return self.items.get(key).map_or_else(|| return key.to_string(), |item| return item.name.to_string());
    }
}

/// More items than this are told as a number.
const NAMED_AT_MOST: usize = 4;

/// The way to having done `key`. An event is no step of its own: it happens.
fn step_to<'a>(reading: &StoryReading<'a>, way: &Way<'a>, key: &'a str) -> Way<'a>
{
    return if reading.story.event(key).is_some() { way.clone() } else { way.through(key) };
}

fn category_of(key: &str) -> &str
{
    return key.split_once('/').map_or(key, |(category, _)| return category);
}
