//! Which items the checklist lists, and how they are put together: by category,
//! by district, or by how far they are from where the player saved.

use super::super::super::san_andreas_mod_ui::{Checklist, ChecklistFilter, ChecklistGrouping, KnownPlace};
use super::super::state_marks::share_of;
use crate::capabilities::world_map::MarkerState;

/// How many items the list of the nearest ones shows.
const NEAREST_LISTED: usize = 200;

/// The group of items whose place the game's files do not give.
const NO_PLACE: &str = "Place not known";
/// The group of items that lie in no district.
const NO_AREA: &str = "Outside every district";

/// One item as the checklist lists it.
pub(super) struct ListedItem
{
    pub(super) category_id: String,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) state: MarkerState,
    /// What stands behind the name: the district, or the category.
    pub(super) hint: String,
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
    /// The category it is, when it is one.
    pub(super) category: Option<usize>,
    pub(super) items: Vec<ListedItem>,
}

/// What the user wants to see.
pub(super) struct ListingRequest<'a>
{
    pub(super) grouping: ChecklistGrouping,
    pub(super) filter: ChecklistFilter,
    /// In lower case and without spaces around it.
    pub(super) search: &'a str,
}

impl ListingRequest<'_>
{
    fn lets_through(&self, state: MarkerState) -> bool
    {
        return match self.filter
        {
            ChecklistFilter::ToDo => state != MarkerState::Done,
            ChecklistFilter::All => true,
            ChecklistFilter::Done => state == MarkerState::Done,
        };
    }

    fn finds(&self, item: &Seen<'_>) -> bool
    {
        let is_in = |text: &str| return text.to_lowercase().contains(self.search);
        return self.search.is_empty()
            || is_in(item.name)
            || is_in(item.category)
            || item.place.and_then(|place| return place.area.as_deref()).is_some_and(is_in);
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
}

impl Seen<'_>
{
    fn listed(&self, hint: String) -> ListedItem
    {
        return ListedItem {
            category_id: self.category_id.to_string(),
            id: self.id.to_string(),
            name: self.name.to_string(),
            state: self.state,
            hint,
        };
    }
}

/// What the list can be put together by now: `None` while the places it needs
/// are still being read, and by category when there are none.
pub(super) fn grouping_to_show(wanted: ChecklistGrouping, is_known: bool, is_placing: bool) -> Option<ChecklistGrouping>
{
    return match wanted
    {
        ChecklistGrouping::Area | ChecklistGrouping::Nearest if !is_known =>
        {
            (!is_placing).then_some(ChecklistGrouping::Category)
        }
        ChecklistGrouping::Category | ChecklistGrouping::Area | ChecklistGrouping::Nearest => Some(wanted),
    };
}

pub(super) fn listed_groups(checklist: &Checklist, request: &ListingRequest<'_>) -> Vec<ItemGroup>
{
    let seen = every_item(checklist);
    return match request.grouping
    {
        ChecklistGrouping::Category => by_category(checklist, request, &seen),
        ChecklistGrouping::Area => by_area(request, &seen),
        ChecklistGrouping::Nearest =>
        {
            let is_start = checklist.players.iter().all(|player| return player.is_start);
            nearest(request, &seen, if is_start { "Nearest to where the game goes on" } else { "Nearest to where you saved" })
        }
    };
}

fn every_item(checklist: &Checklist) -> Vec<Seen<'_>>
{
    let mut seen = Vec::new();
    let categories = checklist.data.progress.categories.iter().zip(&checklist.report.categories);
    for (category_index, (category, report)) in categories.enumerate()
    {
        for (index, item) in category.items.iter().enumerate()
        {
            seen.push(Seen {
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
            });
        }
    }
    return seen;
}

fn by_category(checklist: &Checklist, request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Vec<ItemGroup>
{
    let mut groups: Vec<ItemGroup> = checklist
        .report
        .categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            return ItemGroup {
                key: category.id.clone(),
                name: category.name.clone(),
                done: category.done,
                total: category.total,
                percent: category.percent,
                left: left_over(category.missing, category.unknown, category.unknown_reason.as_deref()),
                category: Some(index),
                items: Vec::new(),
            };
        })
        .collect();
    for item in seen.iter().filter(|item| return request.lets_through(item.state) && request.finds(item))
    {
        if let Some(group) = groups.get_mut(item.category_index)
        {
            let area = item.place.and_then(|place| return place.area.clone()).unwrap_or_default();
            // A shop called after its district needs no second mention of it.
            let area = if item.name.contains(&area) { String::new() } else { area };
            group.items.push(item.listed(area));
        }
    }
    return groups;
}

fn by_area(request: &ListingRequest<'_>, seen: &[Seen<'_>]) -> Vec<ItemGroup>
{
    let mut groups: Vec<(String, Vec<&Seen<'_>>)> = Vec::new();
    for item in seen
    {
        let area = match item.place
        {
            None => NO_PLACE,
            Some(place) => place.area.as_deref().unwrap_or(NO_AREA),
        };
        match groups.iter_mut().find(|(name, _)| return name == area)
        {
            Some((_, items)) => items.push(item),
            None => groups.push((area.to_string(), vec![item])),
        }
    }
    let rank = |name: &str| return (name == NO_PLACE, name == NO_AREA);
    groups.sort_by(|(left, _), (right, _)| return rank(left).cmp(&rank(right)).then_with(|| return left.cmp(right)));
    return groups
        .into_iter()
        .map(|(name, items)| {
            let count = |state: MarkerState| return items.iter().filter(|item| return item.state == state).count();
            let (done, missing, unknown) =
                (count(MarkerState::Done), count(MarkerState::Missing), count(MarkerState::Unknown));
            return ItemGroup {
                key: format!("area:{name}"),
                done,
                total: items.len(),
                percent: f64::from(share_of(done, items.len())) * 100.0,
                left: left_over(missing, unknown, None),
                category: None,
                items: items
                    .iter()
                    .filter(|item| return request.lets_through(item.state) && request.finds(item))
                    .map(|item| return item.listed(item.category.to_string()))
                    .collect(),
                name,
            };
        })
        .collect();
}

fn nearest(request: &ListingRequest<'_>, seen: &[Seen<'_>], name: &str) -> Vec<ItemGroup>
{
    let mut placed: Vec<(f64, &Seen<'_>)> = seen
        .iter()
        .filter(|item| return request.lets_through(item.state) && request.finds(item))
        .filter_map(|item| return Some((item.place?.distance?, item)))
        .collect();
    placed.sort_by(|(left, _), (right, _)| return left.total_cmp(right));
    let total = placed.len();
    let done = placed.iter().filter(|(_, item)| return item.state == MarkerState::Done).count();
    let items: Vec<ListedItem> = placed
        .into_iter()
        .take(NEAREST_LISTED)
        .map(|(distance, item)| {
            let area = item.place.and_then(|place| return place.area.as_deref());
            let hint = match area
            {
                Some(area) if !item.name.contains(area) => format!("{}, {area}, {distance:.0} away", item.category),
                _ => format!("{}, {distance:.0} away", item.category),
            };
            return item.listed(hint);
        })
        .collect();
    return vec![ItemGroup {
        key: "nearest".to_string(),
        name: name.to_string(),
        done,
        total,
        percent: f64::from(share_of(done, total)) * 100.0,
        left: if total > items.len() { format!("the nearest {} of {total}", items.len()) } else { format!("{total} items") },
        category: None,
        items,
    }];
}

/// What a group still misses, in words.
fn left_over(missing: usize, unknown: usize, unknown_reason: Option<&str>) -> String
{
    if let Some(reason) = unknown_reason
    {
        return reason.to_string();
    }
    return match (missing, unknown)
    {
        (0, 0) => "complete".to_string(),
        (missing, 0) => format!("{missing} missing"),
        (0, unknown) => format!("{unknown} not recorded in the save"),
        (missing, unknown) => format!("{missing} missing, {unknown} not recorded in the save"),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn seen<'a>(name: &'a str, state: MarkerState, place: Option<&'a KnownPlace>) -> Seen<'a>
    {
        return Seen { category_index: 0, category_id: "cds", category: "CDs", id: name, name, state, place };
    }

    fn request(grouping: ChecklistGrouping, search: &str) -> ListingRequest<'_>
    {
        return ListingRequest { grouping, filter: ChecklistFilter::ToDo, search };
    }

    fn known(area: Option<&str>, distance: f64) -> KnownPlace
    {
        return KnownPlace { area: area.map(str::to_string), distance: Some(distance) };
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
        let groups = by_area(&request(ChecklistGrouping::Area, ""), &items);
        let names: Vec<&str> = groups.iter().map(|group| return group.name.as_str()).collect();
        assert_eq!(names, ["Harbour", NO_AREA, NO_PLACE]);
        let first = groups.first().expect("the harbour");
        assert_eq!((first.done, first.total, first.items.len()), (1, 2, 1));
    }

    #[test]
    fn a_list_by_place_waits_for_the_places_and_falls_back_without_them()
    {
        use super::{ChecklistGrouping, grouping_to_show};
        for by_place in [ChecklistGrouping::Area, ChecklistGrouping::Nearest]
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
        assert_eq!(names(""), ["CD 2", "CD 1"]);
        assert_eq!(names("airport"), ["CD 1"]);
    }
}
