//! What was made of a checklist already: its lists, the figures of its filters and regions,
//! and what is next. All of that comes out the same until the checklist or the request
//! changes, and making it takes longer than drawing the page. The checklist holds these, and
//! forgets them when it is evaluated or placed anew.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;
use super::listing::{FilterCounts, ItemGroup, KeptRegions, ListingRequest, character_tallies, filter_counts, listed_groups, region_figures};
use super::next_card::{Narrowed, Nearest, nearest_first};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping};
use crate::capabilities::world_map::regions::Tally;

/// So many of a kind are kept: a page asks for one or two, and somebody who goes to and fro
/// between a few filters finds them made.
const MOST_KEPT: usize = 6;

/// Things that were made, each with what they were made for. The newest is last.
struct Kept<Key, Made>
{
    made: RefCell<Vec<(Key, Arc<Made>)>>,
}

impl<Key, Made> Default for Kept<Key, Made>
{
    fn default() -> Self
    {
        return Self { made: RefCell::default() };
    }
}

impl<Key: PartialEq, Made> Kept<Key, Made>
{
    fn of(&self, key: Key, make: impl FnOnce() -> Made) -> Arc<Made>
    {
        let known = self.made.borrow().iter().find(|(known, _)| return *known == key).map(|(_, made)| return Arc::clone(made));
        if let Some(known) = known
        {
            return known;
        }
        // Nothing is borrowed meanwhile: what is made here can ask for something else.
        let made = Arc::new(make());
        let mut all = self.made.borrow_mut();
        if all.len() >= MOST_KEPT
        {
            all.remove(0);
        }
        all.push((key, Arc::clone(&made)));
        return made;
    }
}

/// A [`ListingRequest`] that can be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked
{
    grouping: ChecklistGrouping,
    filter: ChecklistFilter,
    counted_only: bool,
    region: Option<String>,
    character: Option<String>,
    search: String,
}

impl Asked
{
    fn of(request: &ListingRequest<'_>) -> Self
    {
        return Self {
            grouping: request.grouping,
            filter: request.filter,
            counted_only: request.counted_only,
            region: request.region.map(str::to_string),
            character: request.character.map(str::to_string),
            search: request.search.to_string(),
        };
    }
}

/// How the user wants the groups of a list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Wishes
{
    /// The categories that they go for, by their keys.
    pub(super) goals: BTreeSet<String>,
    /// The items of each group stand by the distance.
    pub(super) nearest_first: bool,
}

/// All that is kept of one checklist.
#[derive(Default)]
pub(crate) struct KeptLists
{
    groups: Kept<(Asked, Wishes), Vec<ItemGroup>>,
    counts: Kept<Asked, FilterCounts>,
    regions: Kept<bool, KeptRegions>,
    characters: Kept<(), Vec<Tally>>,
    nearest: Kept<Asked, Option<Nearest>>,
}

pub(super) fn kept_groups(checklist: &Checklist, request: &ListingRequest<'_>, wishes: Wishes) -> Arc<Vec<ItemGroup>>
{
    return checklist.kept.groups.of((Asked::of(request), wishes.clone()), || {
        let mut groups = listed_groups(checklist, request);
        for group in &mut groups
        {
            group.is_goal = group.category.is_some() && wishes.goals.contains(&group.key);
            if wishes.nearest_first
            {
                group.put_nearest_first();
            }
        }
        return groups;
    });
}

pub(super) fn kept_counts(checklist: &Checklist, request: &ListingRequest<'_>) -> Arc<FilterCounts>
{
    return checklist.kept.counts.of(Asked::of(request), || return filter_counts(checklist, request));
}

pub(super) fn kept_regions(checklist: &Checklist, counted_only: bool) -> Arc<KeptRegions>
{
    return checklist.kept.regions.of(counted_only, || return KeptRegions::of(&region_figures(checklist, counted_only)));
}

/// What each of the characters has done of all they can do; nothing where everyone can do
/// everything.
pub(super) fn character_figures(checklist: &Checklist) -> Vec<(&str, Tally)>
{
    let Some(story) = &checklist.report.story else
    {
        return Vec::new();
    };
    let tallies = checklist.kept.characters.of((), || return character_tallies(checklist, story));
    return story.characters().iter().map(String::as_str).zip(tallies.iter().copied()).collect();
}

pub(super) fn kept_nearest(checklist: &Checklist, narrowed: Narrowed<'_>) -> Arc<Option<Nearest>>
{
    let asked = Asked {
        grouping: ChecklistGrouping::Nearest,
        filter: ChecklistFilter::Now,
        counted_only: narrowed.counted_only,
        region: narrowed.region.map(str::to_string),
        character: narrowed.character.map(str::to_string),
        search: String::new(),
    };
    return checklist.kept.nearest.of(asked, || return nearest_first(checklist, narrowed));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::window::{CompletionPanelState, fixture_checklist};
    use crate::capabilities::progress::ManualMarks;

    fn request(filter: ChecklistFilter) -> ListingRequest<'static>
    {
        return ListingRequest { grouping: ChecklistGrouping::Category, filter, counted_only: false, region: None, character: None, search: "" };
    }

    #[test]
    fn a_list_is_made_once_for_each_request()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let listed = |filter: ChecklistFilter, wishes: Wishes| return kept_groups(&checklist, &request(filter), wishes);
        let first = listed(ChecklistFilter::ToDo, Wishes::default());
        assert!(Arc::ptr_eq(&first, &listed(ChecklistFilter::ToDo, Wishes::default())), "the same one again");
        let done = listed(ChecklistFilter::Done, Wishes::default());
        assert!(!Arc::ptr_eq(&first, &done), "another filter has a list of its own");
        assert!(Arc::ptr_eq(&first, &listed(ChecklistFilter::ToDo, Wishes::default())), "and the one before is still there");
        let goal = first.iter().find(|group| return group.category.is_some()).map(|group| return group.key.clone()).expect("a category");
        let with_goal = listed(ChecklistFilter::ToDo, Wishes { goals: BTreeSet::from([goal.clone()]), nearest_first: false });
        assert!(with_goal.iter().any(|group| return group.is_goal && group.key == goal) && !first.iter().any(|group| return group.is_goal));
    }

    /// The first item of which the save says nothing: a mark of the user counts for it.
    fn one_that_can_be_marked(checklist: &Checklist) -> (String, String)
    {
        let known = checklist.data.progress.categories.iter().zip(&checklist.report.categories);
        let items = known.flat_map(|(category, report)| return category.items.iter().zip(&report.item_states).map(move |(item, state)| return (&category.id, &item.id, state)));
        let mut unknown = items.filter(|(_, _, state)| return state.is_none());
        return unknown.next().map(|(category, item, _)| return (category.clone(), item.clone())).expect("the save does not know everything");
    }

    #[test]
    fn a_mark_is_seen_at_once_and_no_list_of_before()
    {
        let mut panel = CompletionPanelState::default();
        panel.show(Ok(fixture_checklist(&ManualMarks::default())));
        let done = |panel: &CompletionPanelState| {
            let checklist = panel.checklist.as_ref().expect("the checklist");
            let request = request(ChecklistFilter::Done);
            let listed = kept_groups(checklist, &request, Wishes::default()).iter().map(|group| return group.items.len()).sum::<usize>();
            return (listed, kept_counts(checklist, &request).of(ChecklistFilter::Done), kept_regions(checklist, false).told().tallies.all().done);
        };
        let before = done(&panel);
        let (category, item) = one_that_can_be_marked(panel.checklist.as_ref().expect("the checklist"));
        // No game is open, so the mark only counts until the window closes.
        let _ = panel.mark(&category, &item, true);
        let after = done(&panel);
        assert_eq!(after, (before.0 + 1, before.1 + 1, before.2 + 1), "{category}, {item}");
        let _ = panel.mark(&category, &item, None);
        assert_eq!(done(&panel), before);
    }

    #[test]
    fn only_a_few_are_kept_and_the_oldest_goes_first()
    {
        let kept: Kept<usize, usize> = Kept::default();
        let mut made = 0;
        let mut ask = |key: usize| {
            kept.of(key, || {
                made += 1;
                return key;
            });
            return made;
        };
        assert_eq!([ask(0), ask(0), ask(1)], [1, 1, 2]);
        for key in 2..=MOST_KEPT
        {
            ask(key);
        }
        let so_far = MOST_KEPT + 1;
        assert_eq!([ask(1), ask(0)], [so_far, so_far + 1], "the first one had to go");
    }

    #[test]
    fn the_figures_of_the_regions_come_back_as_they_were()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let made = region_figures(&checklist, false);
        let kept = kept_regions(&checklist, false);
        let told = kept.told();
        assert_eq!(told.tallies, made.tallies);
        for region in made.tallies.regions().into_iter().map(Some).chain([None])
        {
            assert_eq!(told.open.count(region, None), made.open.count(region, None));
            assert!((told.worth(region) - made.worth(region)).abs() < 1e-9);
        }
        for category in &checklist.report.categories
        {
            assert_eq!(told.when(&category.id), made.when(&category.id));
        }
    }
}
