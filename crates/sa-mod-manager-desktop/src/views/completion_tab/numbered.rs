//! Things that only a number tells apart, as the pigeons are: which lists are of that
//! kind, and the lines their numbers stand on: one for each district, below the city it
//! is in, or one for each series.

use std::collections::{BTreeMap, BTreeSet};
use super::listing::{ItemGroup, ListedItem, NO_AREA, NO_PLACE};
use super::sections::{When, listed, when_of};
use crate::capabilities::progress::Availability;
use crate::capabilities::world_map::MarkerState;
use crate::capabilities::world_map::regions::region_name;

/// Fewer things than this are read sooner by their names.
const LEAST_ITEMS: usize = 6;

/// A longer number is a name, as the call sign of a car is.
const MOST_DIGITS: usize = 3;

/// `Pigeon 12`, `The Docks (tag 07)` or `Car race, level 4`: what is counted, and which one it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Numbered<'n>
{
    series: &'n str,
    pub(super) number: u16,
}

impl<'n> Numbered<'n>
{
    pub(super) fn of(name: &'n str) -> Option<Self>
    {
        // Behind a place the number stands between brackets.
        let counted = name.strip_suffix(')').and_then(|name| return name.rsplit_once(" (")).map_or(name, |(_, counted)| return counted);
        let words = counted.trim_end_matches(|sign: char| return sign.is_ascii_digit());
        let digits = counted.get(words.len()..)?;
        if !words.ends_with(' ') || digits.len() > MOST_DIGITS
        {
            return None;
        }
        let series = words.trim_end();
        // The unit of a series need not be told: `Car race, level`.
        let series = series.rsplit_once(", ").map_or(series, |(series, _)| return series);
        return Some(Self { series, number: digits.parse().ok()? });
    }
}

/// Everything of a group that a board shows: what is listed, and then what the filter
/// leaves out of the whole.
pub(super) fn on_the_board(group: &ItemGroup) -> impl Iterator<Item = &ListedItem>
{
    return group.items.iter().chain(group.beside.iter().flatten());
}

/// Whether the names of a group say no more than a number.
pub(super) fn is_numbered(group: &ItemGroup) -> bool
{
    let mut shown = on_the_board(group).peekable();
    return group.category.is_some()
        && group.total >= LEAST_ITEMS
        && shown.peek().is_some()
        && shown.all(|item| return Numbered::of(&item.name).is_some());
}

/// The numbers that stand on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line
{
    /// The district or the series; empty where all of the list is one.
    pub(super) name: String,
    /// Which items of the board, by their numbers.
    pub(super) items: Vec<usize>,
}

/// Lines that belong together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Block
{
    /// The city or county; none where the lines are not districts.
    pub(super) region: Option<String>,
    pub(super) lines: Vec<Line>,
}

impl Block
{
    pub(super) fn items(&self) -> impl Iterator<Item = usize> + '_
    {
        return self.lines.iter().flat_map(|line| return line.items.iter().copied());
    }
}

/// The lines of these items. What has become of an item does not move it: only where it
/// is does, and how far that is when the nearest are to stand first.
pub(super) fn blocks_of(items: &[&ListedItem], is_nearest_first: bool) -> Vec<Block>
{
    let numbers: Vec<Option<Numbered<'_>>> = items.iter().map(|item| return Numbered::of(&item.name)).collect();
    let number_of = |index: &usize| return numbers.get(*index).copied().flatten().map(|numbered| return numbered.number);
    let series: BTreeSet<&str> = numbers.iter().flatten().map(|numbered| return numbered.series).collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    if is_nearest_first
    {
        let way = |index: &usize| return items.get(*index).and_then(|item| return item.distance()).unwrap_or(f64::INFINITY);
        order.sort_by(|one, other| return way(one).total_cmp(&way(other)));
    }
    let mut blocks: Vec<Block> = Vec::new();
    for index in order
    {
        let Some((item, numbered)) = items.get(index).zip(numbers.get(index).copied().flatten()) else
        {
            continue;
        };
        let place = item.place.as_ref();
        let (region, name) = match place
        {
            _ if series.len() > 1 => (None, numbered.series),
            None => (None, NO_PLACE),
            Some(place) => (Some(region_name(place.region.as_deref())), place.area.as_deref().unwrap_or(NO_AREA)),
        };
        let at = blocks.iter().position(|block| return block.region.as_deref() == region).unwrap_or(blocks.len());
        if at == blocks.len()
        {
            blocks.push(Block { region: region.map(str::to_string), lines: Vec::new() });
        }
        let Some(block) = blocks.get_mut(at) else
        {
            continue;
        };
        match block.lines.iter_mut().find(|line| return line.name == name)
        {
            Some(line) => line.items.push(index),
            None => block.lines.push(Line { name: name.to_string(), items: vec![index] }),
        }
    }
    for block in &mut blocks
    {
        block.lines.iter_mut().for_each(|line| return line.items.sort_by_key(number_of));
        if !is_nearest_first && series.len() < 2
        {
            block.lines.sort_by_cached_key(|line| return (line.name == NO_AREA, line.name.to_lowercase()));
        }
    }
    // What opens sooner stands first, and what has no place last.
    let opens_in = |block: &Block| return block.items().filter_map(|index| return items.get(index)).map(|item| return away(item)).min();
    blocks.sort_by_cached_key(|block| return (block.region.is_none(), opens_in(block)));
    // That the only line has no place need not be said.
    if let [Block { region: None, lines }] = blocks.as_mut_slice()
        && let [line] = lines.as_mut_slice()
    {
        line.name.clear();
    }
    return blocks;
}

/// So many missions have to be done before it; none for what is done or open.
fn away(item: &ListedItem) -> usize
{
    return match item.standing.as_ref().filter(|_| return item.state != MarkerState::Done).map(|standing| return &standing.availability)
    {
        Some(Availability::Later(waiting)) => waiting.away,
        _ => 0,
    };
}

/// What all that is left of these waits for: `after “The Bridge”, 3 missions away`.
/// Nothing where something can be done, or where they wait for different things.
pub(super) fn shared_wait<'i>(items: impl Iterator<Item = &'i ListedItem>) -> Option<String>
{
    let mut waits: BTreeMap<&[String], Option<String>> = BTreeMap::new();
    for item in items.filter(|item| return item.state != MarkerState::Done)
    {
        let Some(Availability::Later(waiting)) = item.standing.as_ref().map(|standing| return &standing.availability) else
        {
            return None;
        };
        waits.insert(waiting.after.as_slice(), waiting.away_in_words());
    }
    let (after, distance) = waits.pop_first().filter(|_| return waits.is_empty())?;
    let after = (!after.is_empty()).then(|| return format!("after {}", listed(after)))?;
    return Some(distance.map_or(after.clone(), |distance| return format!("{after}, {distance}")));
}

/// How far a part of the board is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Count
{
    pub(super) done: usize,
    pub(super) now: usize,
    pub(super) total: usize,
}

impl Count
{
    pub(super) fn of<'i>(items: impl Iterator<Item = &'i ListedItem>) -> Self
    {
        let mut count = Self::default();
        for item in items
        {
            let when = when_of(item.state, item.standing.as_ref());
            count.total = count.total.saturating_add(1);
            count.done = count.done.saturating_add(usize::from(when == When::Done));
            count.now = count.now.saturating_add(usize::from(when == When::Now));
        }
        return count;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::card_sections::tests::{group, item};
    use crate::capabilities::progress::Waiting;

    /// A thing at a place, so many missions away.
    fn at(name: &str, (region, area): (&str, &str), away: usize) -> ListedItem
    {
        let availability = match away
        {
            0 => Availability::Now { ends: None },
            away => Availability::Later(Waiting { after: vec!["The Bridge".to_string()], away, missions: away, ..Waiting::default() }),
        };
        let mut made = item(Some(100.0), availability);
        made.name = name.to_string();
        if let Some(place) = &mut made.place
        {
            (place.region, place.area) = (Some(region.to_string()), Some(area.to_string()));
        }
        return made;
    }

    fn in_words(items: &[ListedItem], is_nearest_first: bool) -> Vec<String>
    {
        let items: Vec<&ListedItem> = items.iter().collect();
        let number = |index: &usize| return items.get(*index).and_then(|item| return Numbered::of(&item.name)).map_or(0, |numbered| return numbered.number);
        let blocks = blocks_of(&items, is_nearest_first);
        return blocks
            .iter()
            .flat_map(|block| {
                return block.lines.iter().map(|line| {
                    let numbers: Vec<String> = line.items.iter().map(|index| return number(index).to_string()).collect();
                    return format!("{}/{}: {}", block.region.as_deref().unwrap_or("-"), line.name, numbers.join(" "));
                });
            })
            .collect();
    }

    #[test]
    fn a_name_is_a_number_where_that_is_all_that_tells_it_apart()
    {
        let read = |name: &'static str| return Numbered::of(name).map(|found| return (found.series, found.number));
        assert_eq!(read("Pigeon 12"), Some(("Pigeon", 12)));
        assert_eq!(read("Tag 07"), Some(("Tag", 7)));
        assert_eq!(read("The Docks (oyster 42)"), Some(("oyster", 42)));
        assert_eq!(read("Car race (Harbour), level 4"), Some(("Car race (Harbour)", 4)));
        assert_eq!([read("East Beach (EBE1)"), read("The Bridge"), read("Call 5550"), read("12")], [None; 4]);
    }

    #[test]
    fn numbers_stand_by_their_district_below_the_city_that_opens_first()
    {
        let items = [
            at("Tag 4", ("Island", "Pier"), 3),
            at("Tag 12", ("City", "Park"), 0),
            at("Tag 3", ("City", "Park"), 5),
            at("Tag 7", ("City", "Docks"), 0),
        ];
        assert_eq!(in_words(&items, false), ["City/Docks: 7", "City/Park: 3 12", "Island/Pier: 4"]);
    }

    #[test]
    fn a_number_that_is_ticked_off_keeps_its_place()
    {
        let mut items = [at("Tag 1", ("City", "Park"), 0), at("Tag 2", ("City", "Park"), 0), at("Tag 3", ("City", "Docks"), 0)];
        let before = in_words(&items, false);
        if let Some(first) = items.first_mut()
        {
            (first.state, first.standing) = (MarkerState::Done, None);
        }
        // What is done stands behind the others in the group.
        items.rotate_left(1);
        assert_eq!(in_words(&items, false), before);
    }

    #[test]
    fn the_nearest_district_can_stand_first()
    {
        let mut items = [at("Tag 1", ("City", "Docks"), 0), at("Tag 2", ("City", "Park"), 0)];
        if let Some(place) = items.last_mut().and_then(|item| return item.place.as_mut())
        {
            place.distance = Some(5.0);
        }
        assert_eq!(in_words(&items, true), ["City/Park: 2", "City/Docks: 1"]);
    }

    #[test]
    fn several_series_have_a_line_each_and_one_without_places_has_no_name()
    {
        let levels = ["Car race, level 1", "Car race, level 2", "Boat race, level 1"].map(|name| return at(name, ("City", "Park"), 0));
        assert_eq!(in_words(&levels, false), ["-/Car race: 1 2", "-/Boat race: 1"]);
        let placeless = ["Tag 2", "Tag 1"].map(|name| return ListedItem { place: None, ..at(name, ("", ""), 0) });
        assert_eq!(in_words(&placeless, false), ["-/: 1 2"]);
        let in_one_place = ["Tag 2", "Tag 1"].map(|name| return at(name, ("City", "Park"), 0));
        assert_eq!(in_words(&in_one_place, false), ["City/Park: 1 2"]);
    }

    #[test]
    fn a_group_is_a_board_when_all_of_it_has_numbers()
    {
        let tags = |last: &str| {
            let names = ["Tag 1", "Tag 2", last];
            return ItemGroup { items: names.map(|name| return at(name, ("City", "Park"), 0)).into(), ..group("Tags", (4, 7), false, 3) };
        };
        assert!(is_numbered(&tags("Tag 3")));
        assert!(!is_numbered(&tags("The last tag")));
        assert!(!is_numbered(&ItemGroup { total: 3, ..tags("Tag 3") }), "a few are read sooner by their names");
        assert!(!is_numbered(&ItemGroup { category: None, ..tags("Tag 3") }), "a list of several kinds needs their names");
        let all_done = ItemGroup { beside: Some(tags("Tag 3").items), items: Vec::new(), ..tags("Tag 3") };
        assert!(is_numbered(&all_done), "what is complete is worth seeing too");
    }

    #[test]
    fn a_reason_is_told_once_where_all_wait_for_the_same()
    {
        let waiting = [at("Tag 1", ("City", "Park"), 3), at("Tag 2", ("City", "Park"), 3)];
        assert_eq!(shared_wait(waiting.iter()).as_deref(), Some("after “The Bridge”, 3 missions away"));
        let open = at("Tag 3", ("City", "Park"), 0);
        assert_eq!(shared_wait(waiting.iter().chain([&open])), None);
        let done = ListedItem { state: MarkerState::Done, standing: None, ..open };
        assert_eq!(Count::of(waiting.iter().chain([&done])), Count { done: 1, now: 0, total: 3 });
        assert!(shared_wait([&done].into_iter()).is_none());
    }
}
