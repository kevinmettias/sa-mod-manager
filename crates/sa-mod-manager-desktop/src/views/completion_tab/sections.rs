//! The items of an open group, put together by when they can be done: first what
//! is open now, then what waits, with a reason that several share told once.

use std::collections::BTreeMap;
use super::listing::ListedItem;
use super::super::hint::Hint;
use super::super::hints;
use crate::capabilities::progress::{Availability, ItemStanding};
use crate::capabilities::world_map::MarkerState;

/// So many items that wait for the same get a heading of their own.
const LEAST_SHARED: usize = 3;

/// When an item can be done, in the order that the sections stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum When
{
    Now,
    Later,
    /// Neither the save nor the package says.
    Unsaid,
    Missed,
    Done,
}

pub(super) fn when_of(state: MarkerState, standing: Option<&ItemStanding>) -> When
{
    if state == MarkerState::Done
    {
        return When::Done;
    }
    return match standing.map(|standing| return &standing.availability)
    {
        Some(Availability::Now { .. }) => When::Now,
        Some(Availability::Later(_)) => When::Later,
        Some(Availability::Missed { .. }) => When::Missed,
        Some(Availability::Unsaid) | None => When::Unsaid,
    };
}

/// What stands over a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SectionHead
{
    pub(super) when: When,
    pub(super) text: String,
}

impl SectionHead
{
    /// What there is to say about a heading of this kind.
    pub(super) fn hint(&self) -> &'static Hint
    {
        return match self.when
        {
            When::Now => &hints::completion::SECTION_NOW,
            When::Later if self.text == hints::completion::SECTION_LATER.name => &hints::completion::SECTION_LATER,
            When::Later => &hints::completion::SECTION_AFTER,
            When::Unsaid => &hints::completion::SECTION_UNSAID,
            When::Missed => &hints::completion::SECTION_MISSED,
            When::Done => &hints::completion::SECTION_DONE,
        };
    }
}

/// Items of a group that stand together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Section
{
    /// None where there is only one kind of items, and nothing to tell of it.
    pub(super) head: Option<SectionHead>,
    /// The heading tells what they wait for, so the items need not.
    pub(super) is_reason_told: bool,
    /// Which items of the group, in the order of the group.
    pub(super) items: Vec<usize>,
}

/// The missions that an item waits for, and how many are to be done until then.
pub(super) fn waits_for(item: &ListedItem) -> Option<(usize, &[String])>
{
    if item.state == MarkerState::Done
    {
        return None;
    }
    return match item.standing.as_ref().map(|standing| return &standing.availability)
    {
        Some(Availability::Later(waiting)) if !waiting.after.is_empty() => Some((waiting.away, waiting.after.as_slice())),
        _ => None,
    };
}

/// What several items wait for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Reason
{
    /// How many missions away the nearest of the items is: what comes sooner
    /// stands first.
    away: usize,
    after: Vec<String>,
}

fn head_of(when: When, reason: Option<&Reason>) -> SectionHead
{
    let text = match (when, reason)
    {
        (_, Some(reason)) => format!("After {}", listed(&reason.after)),
        (When::Now, None) => hints::completion::SECTION_NOW.name.to_string(),
        (When::Later, None) => hints::completion::SECTION_LATER.name.to_string(),
        (When::Unsaid, None) => hints::completion::SECTION_UNSAID.name.to_string(),
        (When::Missed, None) => hints::completion::SECTION_MISSED.name.to_string(),
        (When::Done, None) => hints::completion::SECTION_DONE.name.to_string(),
    };
    return SectionHead { when, text };
}

/// `“A”, “B” and “C”`.
pub(super) fn listed(names: &[String]) -> String
{
    let quoted: Vec<String> = names.iter().map(|name| return if name.contains('“') { name.clone() } else { format!("“{name}”") }).collect();
    return match quoted.as_slice()
    {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
}

/// The sections of these items. A single kind has no heading, unless it is a
/// reason that all of them share.
pub(super) fn sections_of(items: &[ListedItem]) -> Vec<Section>
{
    let mut waiting: BTreeMap<&[String], (usize, usize)> = BTreeMap::new();
    for (away, after) in items.iter().filter_map(waits_for)
    {
        let (count, nearest) = waiting.entry(after).or_insert((0, away));
        *count = count.saturating_add(1);
        *nearest = away.min(*nearest);
    }
    return gathered(items, |item| {
        let (_, after) = waits_for(item)?;
        let (count, away) = waiting.get(after).copied()?;
        return (count >= LEAST_SHARED).then(|| return Reason { away, after: after.to_vec() });
    });
}

/// The sections of a list by distance. Each item keeps its reason, so that the
/// nearest stand first whatever they wait for.
pub(super) fn sections_by_distance(items: &[ListedItem]) -> Vec<Section>
{
    return gathered(items, |_| return None);
}

/// Put what opens sooner before what opens later. What is as far off keeps its order, and so
/// does what waits for nothing.
pub(super) fn soonest_first(sections: &mut [Section], items: &[ListedItem])
{
    let away = |index: &usize| {
        let standing = items.get(*index).filter(|item| return item.state != MarkerState::Done).and_then(|item| return item.standing.as_ref());
        return match standing.map(|standing| return &standing.availability)
        {
            Some(Availability::Later(waiting)) => (waiting.missions, waiting.away),
            _ => (0, 0),
        };
    };
    for section in sections
    {
        section.items.sort_by_key(away);
    }
}

fn gathered(items: &[ListedItem], reason_of: impl Fn(&ListedItem) -> Option<Reason>) -> Vec<Section>
{
    // What has no reason to share comes after what has one.
    let mut sections: BTreeMap<(When, bool, Option<Reason>), Vec<usize>> = BTreeMap::new();
    for (index, item) in items.iter().enumerate()
    {
        let reason = reason_of(item);
        let when = when_of(item.state, item.standing.as_ref());
        sections.entry((when, reason.is_none(), reason)).or_default().push(index);
    }
    let is_one = sections.len() == 1;
    return sections
        .into_iter()
        .map(|((when, _, reason), items)| {
            let head = (!is_one || reason.is_some()).then(|| return head_of(when, reason.as_ref()));
            return Section { head, is_reason_told: reason.is_some(), items };
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::{Facts, Waiting};

    fn item(name: &str, state: MarkerState, availability: Option<Availability>) -> ListedItem
    {
        return ListedItem {
            category_id: "races".to_string(),
            category: "Races".to_string(),
            id: name.to_string(),
            name: name.to_string(),
            state,
            place: None,
            is_needed: None,
            worth: None,
            hint: String::new(),
            standing: availability.map(|availability| {
                return ItemStanding { availability, facts: Facts::default(), name: name.to_string(), category: "Races".to_string() };
            }),
            person: None,
            characters: Vec::new(),
        };
    }

    fn after(name: &str, missions: &[&str], away: usize) -> ListedItem
    {
        let after = missions.iter().map(|mission| return (*mission).to_string()).collect();
        let waiting = Waiting { after, away, missions: away, from: None, ends: None, only_without: false };
        return item(name, MarkerState::Missing, Some(Availability::Later(waiting)));
    }

    fn told(sections: Vec<Section>) -> Vec<(Option<String>, Vec<usize>)>
    {
        return sections.into_iter().map(|section| return (section.head.map(|head| return head.text), section.items)).collect();
    }

    fn head(text: &str) -> Option<String>
    {
        return Some(text.to_string());
    }

    #[test]
    fn what_opens_sooner_stands_first_and_the_rest_keeps_its_order()
    {
        let far = |name: &str, missions: usize| {
            let waiting = Waiting { after: vec![format!("before {name}")], away: missions, missions, ..Waiting::default() };
            return item(name, MarkerState::Missing, Some(Availability::Later(waiting)));
        };
        let now = |name: &str| return item(name, MarkerState::Missing, Some(Availability::Now { ends: None }));
        let items = [now("b"), far("eighth", 8), now("a"), far("first", 1), far("also eighth", 8), far("third", 3)];
        let mut sections = sections_of(&items);
        soonest_first(&mut sections, &items);
        let names = |section: &Section| return section.items.iter().filter_map(|index| return items.get(*index)).map(|item| return item.name.clone()).collect::<Vec<_>>();
        assert_eq!(sections.iter().map(names).collect::<Vec<_>>(), [vec!["b", "a"], vec!["first", "third", "eighth", "also eighth"]]);
    }

    #[test]
    fn what_can_be_done_now_stands_first_and_a_shared_reason_is_told_once()
    {
        let items = [
            after("Little Loop", &["Back to School", "Deconstruction"], 30),
            after("Vinewood", &["Back to School", "Deconstruction"], 30),
            after("Dirt Track", &["Yay Ka-Boom-Boom"], 40),
            item("8-Track", MarkerState::Missing, Some(Availability::Now { ends: None })),
            after("Freeway", &["Back to School", "Deconstruction"], 29),
            item("Lowrider", MarkerState::Done, None),
        ];
        assert_eq!(told(sections_of(&items)), [
            (head("Can be done now"), vec![3]),
            (head("After “Back to School” and “Deconstruction”"), vec![0, 1, 4]),
            (head("Later"), vec![2]),
            (head("Done"), vec![5]),
        ]);
    }

    #[test]
    fn items_that_wait_for_different_missions_keep_their_own_reasons()
    {
        let items = [after("Bridge", &["Quay"], 1), after("Tower", &["Bridge"], 2)];
        assert_eq!(told(sections_of(&items)), [(None, vec![0, 1])], "one kind, and nothing that they share");
    }

    #[test]
    fn a_list_by_distance_parts_only_what_waits_from_what_does_not()
    {
        let items = [
            item("8-Track", MarkerState::Missing, Some(Availability::Now { ends: None })),
            after("A", &["Quay"], 2),
            after("B", &["Bridge"], 1),
            after("C", &["Quay"], 2),
            after("D", &["Quay"], 2),
        ];
        assert_eq!(told(sections_by_distance(&items)), [(head("Can be done now"), vec![0]), (head("Later"), vec![1, 2, 3, 4])]);
    }

    #[test]
    fn a_reason_that_all_share_is_still_told()
    {
        let items = [after("A", &["Quay"], 1), after("B", &["Quay"], 1), after("C", &["Quay"], 1)];
        assert_eq!(told(sections_of(&items)), [(head("After “Quay”"), vec![0, 1, 2])]);
    }

    #[test]
    fn a_game_without_a_story_has_no_headings()
    {
        let items = [item("One", MarkerState::Missing, None), item("Two", MarkerState::Missing, None)];
        assert_eq!(told(sections_of(&items)), [(None, vec![0, 1])]);
    }
}
