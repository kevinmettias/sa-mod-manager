//! The items of an open group, put together by when they can be done: first what
//! is open now, then what waits, with a reason that several share told once.

use super::listing::ListedItem;
use crate::capabilities::progress::Availability;
use crate::capabilities::world_map::MarkerState;

/// So many items that wait for the same get a heading of their own.
const LEAST_SHARED: usize = 3;

/// When the items of a section can be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum When
{
    Now,
    Later,
    /// Neither the save nor the package says.
    Unsaid,
    Missed,
    Done,
}

/// What stands over a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SectionHead
{
    pub(super) when: When,
    pub(super) text: String,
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

/// Which section an item belongs to, in the order that they stand in. What
/// waits stands by how many missions away it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place
{
    Now,
    Shared { away: usize, after: Vec<String> },
    Later,
    Unsaid,
    Missed,
    Done,
}

/// The missions that an item waits for, and how many are to be done until then.
fn waits_for(item: &ListedItem) -> Option<(usize, &[String])>
{
    return match item.standing.as_ref().map(|standing| return &standing.availability)
    {
        Some(Availability::Later(waiting)) if !waiting.after.is_empty() => Some((waiting.away, waiting.after.as_slice())),
        _ => None,
    };
}

fn place_of(item: &ListedItem, items: &[&ListedItem]) -> Place
{
    if item.state == MarkerState::Done
    {
        return Place::Done;
    }
    if let Some((away, after)) = waits_for(item)
    {
        let sharing = items.iter().filter(|other| return waits_for(other).is_some_and(|(_, others)| return others == after)).count();
        return if sharing >= LEAST_SHARED { Place::Shared { away, after: after.to_vec() } } else { Place::Later };
    }
    return match item.standing.as_ref().map(|standing| return &standing.availability)
    {
        Some(Availability::Now { .. }) => Place::Now,
        Some(Availability::Later(_)) => Place::Later,
        Some(Availability::Missed { .. }) => Place::Missed,
        Some(Availability::Unsaid) | None => Place::Unsaid,
    };
}

fn head_of(place: &Place) -> SectionHead
{
    let (when, text) = match place
    {
        Place::Now => (When::Now, "Can be done now".to_string()),
        Place::Shared { after, .. } => (When::Later, format!("After {}", listed(after))),
        Place::Later => (When::Later, "Later".to_string()),
        Place::Unsaid => (When::Unsaid, "Not known when".to_string()),
        Place::Missed => (When::Missed, "Missed".to_string()),
        Place::Done => (When::Done, "Done".to_string()),
    };
    return SectionHead { when, text };
}

/// `“A”, “B” and “C”`.
fn listed(names: &[String]) -> String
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
pub(super) fn sections_of(items: &[&ListedItem]) -> Vec<Section>
{
    let mut places: Vec<(Place, usize)> = items.iter().enumerate().map(|(index, item)| return (place_of(item, items), index)).collect();
    // Items that wait for the same can be told to be differently far away.
    for index in 0..places.len()
    {
        let Some((Place::Shared { after, .. }, _)) = places.get(index).cloned() else
        {
            continue;
        };
        let nearest = places.iter().filter_map(|(place, _)| return match place
        {
            Place::Shared { away, after: others } if *others == after => Some(*away),
            _ => None,
        });
        let nearest = nearest.min().unwrap_or(0);
        if let Some((Place::Shared { away, .. }, _)) = places.get_mut(index)
        {
            *away = nearest;
        }
    }
    places.sort();
    let mut sections: Vec<(Place, Vec<usize>)> = Vec::new();
    for (place, index) in places
    {
        match sections.last_mut()
        {
            Some((last, items)) if *last == place => items.push(index),
            _ => sections.push((place, vec![index])),
        }
    }
    let is_one = sections.len() == 1;
    return sections
        .into_iter()
        .map(|(place, items)| {
            let is_reason_told = matches!(place, Place::Shared { .. });
            let head = (!is_one || is_reason_told).then(|| return head_of(&place));
            return Section { head, is_reason_told, items };
        })
        .collect();
}

/// All of the items as they come: for a list whose order says something itself.
pub(super) fn unsectioned(count: usize) -> Vec<Section>
{
    return vec![Section { head: None, is_reason_told: false, items: (0..count).collect() }];
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::{Facts, ItemStanding, Waiting};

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
            hint: String::new(),
            standing: availability.map(|availability| {
                return ItemStanding { availability, facts: Facts::default(), name: name.to_string(), category: "Races".to_string() };
            }),
            person: None,
        };
    }

    fn after(name: &str, missions: &[&str], away: usize) -> ListedItem
    {
        let after = missions.iter().map(|mission| return (*mission).to_string()).collect();
        let waiting = Waiting { after, away, missions: away, ends: None, only_without: false };
        return item(name, MarkerState::Missing, Some(Availability::Later(waiting)));
    }

    fn told(items: &[ListedItem]) -> Vec<(Option<String>, Vec<usize>)>
    {
        let items: Vec<&ListedItem> = items.iter().collect();
        return sections_of(&items).into_iter().map(|section| return (section.head.map(|head| return head.text), section.items)).collect();
    }

    fn head(text: &str) -> Option<String>
    {
        return Some(text.to_string());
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
        assert_eq!(told(&items), [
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
        let items: Vec<&ListedItem> = items.iter().collect();
        assert_eq!(sections_of(&items), unsectioned(2), "one kind, and nothing that they share");
    }

    #[test]
    fn a_reason_that_all_share_is_still_told()
    {
        let items = [after("A", &["Quay"], 1), after("B", &["Quay"], 1), after("C", &["Quay"], 1)];
        assert_eq!(told(&items), [(head("After “Quay”"), vec![0, 1, 2])]);
    }

    #[test]
    fn a_game_without_a_story_has_no_headings()
    {
        let items = [item("One", MarkerState::Missing, None), item("Two", MarkerState::Missing, None)];
        assert_eq!(told(&items), [(None, vec![0, 1])]);
    }
}
