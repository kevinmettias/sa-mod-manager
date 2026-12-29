//! What to do next, beside the checklist: of each kind of thing that can be done
//! now the one that is nearest to where the player is, and a route through
//! all of them.

use eframe::egui;
use super::ChecklistAction;
use super::group_cards::GroupSign;
use super::item_row::{ItemRow, facts_of_item, sign_of_item, small_font};
use super::region_table::WantedList;
use super::route_card::{PlannedWay, route_card};
use super::route_wish::route_menu;
use super::kept_lists::kept_nearest;
use super::listing::{ListedItem, ListingRequest, listed_groups};
use super::super::cards::{CARD_GAP, card, heading};
use super::super::compact_text::{Piece, as_sentence, distance_in_words};
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, Said, hint_below, title_of_card};
use super::super::hints;
use super::super::first_of_kind::{Turn, TurnWords, first_of_each_kind};
use super::super::icons::Icon;
use super::super::state_marks::availability_color;
use super::sections::When;
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, MarkerKey, OpenVenue, worth_a_visit};
use super::super::page_parts::thousands;
use crate::capabilities::progress::{Availability, Ending, ItemStanding, ShoppingList, StoryStanding, Urgency};
use std::collections::BTreeSet;

/// What the checklist is narrowed to, which holds here too, and what the player
/// goes for.
#[derive(Clone, Copy)]
pub(super) struct Narrowed<'a>
{
    pub(super) counted_only: bool,
    pub(super) region: Option<&'a str>,
    pub(super) character: Option<&'a str>,
    pub(super) goals: &'a BTreeSet<String>,
    /// The route that the player follows.
    pub(super) way: Option<PlannedWay<'a>>,
}

/// From this width on, the button for a route says all of it.
const WHOLE_BUTTON: f32 = 330.0;
/// And for a single word on it, beside the heading.
const SHORT_BUTTON: f32 = 262.0;

/// Below a route there are still so many kinds.
const LEAST_KINDS: usize = 3;

/// With room for this many kinds a second shop stands below the first.
const ROOM_FOR_SHOPS: usize = 6;
const MOST_SHOPS: usize = 2;

/// The nearest item of one kind.
pub(super) struct NextItem<'a>
{
    pub(super) item: &'a ListedItem,
    /// How many others of its category can be done now.
    pub(super) others: usize,
    turn: Turn,
    pub(super) is_goal: bool,
}

/// The nearest of each kind, those of the goals first.
fn next_items<'l>(nearest: &'l [ListedItem], goals: &BTreeSet<String>, story: Option<&StoryStanding>) -> Vec<NextItem<'l>>
{
    let things = nearest.iter().map(|item| {
        let turn = Turn::of(item.standing.as_ref(), item.is_needed);
        return (item.category_id.as_str(), turn.in_story(story, [&item.category_id, &item.id]));
    });
    let firsts = first_of_each_kind(things).into_iter();
    let next = firsts.filter_map(|first| {
        let item = nearest.get(first.at)?;
        return Some(NextItem { item, others: first.others, turn: first.turn, is_goal: goals.contains(&item.category_id) });
    });
    let (mut goals, others): (Vec<NextItem<'l>>, Vec<NextItem<'l>>) = next.partition(|next| return next.is_goal);
    goals.extend(others);
    return goals;
}

/// What the order of the list is. The story stands first however far it is, and that would
/// look like a mistake if nothing said so.
fn caption(kinds: &[NextItem<'_>], from: &str) -> String
{
    let away = |next: &NextItem<'_>| return next.item.place.as_ref().and_then(|place| return place.distance);
    let first = kinds.first().and_then(away);
    let is_nearest = kinds.iter().skip(1).filter_map(away).all(|other| return first.is_none_or(|first| return first <= other));
    return if is_nearest { format!("Nearest of its kind to {from}") } else { "What matters most first, then by distance".to_string() };
}

/// How much money or which skill is missing, where the hint tells an ending instead.
fn shortage_beside_an_ending(standing: &ItemStanding) -> Option<String>
{
    if standing.is_within_reach() || !matches!(standing.availability, Availability::Now { ends: Some(_) })
    {
        return None;
    }
    return ItemStanding { availability: Availability::Now { ends: None }, ..standing.clone() }.hint();
}

/// What can be done now and never again once the story has gone on.
struct AtRisk
{
    count: usize,
    /// What the first of it ends with.
    first: Ending,
}

impl AtRisk
{
    /// Nothing where all of that is far off or may never happen.
    fn among<'i>(items: impl Iterator<Item = &'i ListedItem>) -> Option<Self>
    {
        let last = |item: &'i ListedItem| return item.standing.as_ref()?.availability.ending()?.for_good();
        let endings: Vec<&Ending> = items.filter_map(last).filter(|ending| return ending.urgency() < Urgency::Far).collect();
        let first = endings.iter().min_by_key(|ending| return ending.away)?;
        return Some(Self { count: endings.len(), first: (*first).clone() });
    }

    fn show(&self, ui: &mut egui::Ui) -> egui::Response
    {
        let ink = theme::ink(ui, colors(ui).warning);
        let name = if self.count == 1 { "1 can soon be lost for good".to_string() } else { format!("{} can soon be lost for good", self.count) };
        let first = self.first.in_words();
        let row = ItemRow {
            sign: Some(GroupSign::Icon(Icon::Clock)),
            name: &name,
            person: None,
            below: vec![Piece::new(format!("first with {first}"), &small_font(), ink)],
            end: String::new(),
            end_color: ink,
            is_open: None,
        };
        return row.show(ui).explained(hints::story::AT_RISK.named(name.as_str()).now(format!("The first of it is lost with {first}.")));
    }
}

/// What the card is made of: everything with a place that can be done now, the nearest first.
/// Where the save does not say where the player is, it is everything in the order of the
/// checklist.
pub(super) struct Nearest
{
    items: Vec<ListedItem>,
    is_by_distance: bool,
    /// How much can be done now with what has no place: so much the whole list then shows.
    all: usize,
    at_risk: Option<AtRisk>,
}

/// The order the things are looked through in. Nothing before their places are read: until
/// then nobody knows whether there will be a distance.
fn grouping_of(knows_player: bool, knows_places: bool) -> Option<ChecklistGrouping>
{
    return if knows_player { Some(ChecklistGrouping::Nearest) } else { knows_places.then_some(ChecklistGrouping::Category) };
}

/// Made once for each request: ask [`kept_nearest`] for it.
pub(super) fn nearest_first(checklist: &Checklist, narrowed: Narrowed<'_>) -> Option<Nearest>
{
    let grouping = grouping_of(!checklist.players.is_empty(), !checklist.places.is_empty())?;
    let is_by_distance = grouping == ChecklistGrouping::Nearest;
    let request = ListingRequest {
        grouping,
        filter: ChecklistFilter::Now.where_told(checklist.report.story.is_some()),
        counted_only: narrowed.counted_only,
        region: narrowed.region,
        character: narrowed.character,
        search: "",
    };
    let groups = listed_groups(checklist, &request);
    let all = groups.iter().map(|group| return group.items.len()).sum();
    let at_risk = AtRisk::among(groups.iter().flat_map(|group| return &group.items));
    let groups = groups.into_iter().take(if is_by_distance { 1 } else { usize::MAX });
    let items: Vec<ListedItem> = groups.flat_map(|group| return group.items).collect();
    return (!items.is_empty()).then_some(Nearest { items, is_by_distance, all, at_risk });
}

/// What the card lists with so many kinds at most, for a map to mark.
pub(super) fn nearest_of_each_kind(checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Vec<MarkerKey>
{
    let nearest = kept_nearest(checklist, narrowed);
    let items = nearest.as_ref().as_ref().map(|nearest| return nearest.items.as_slice()).unwrap_or_default();
    return next_items(items, narrowed.goals, checklist.report.story.as_ref()).iter().take(most).map(|next| return next.item.key()).collect();
}

/// The route that is planned, and what to do next beside it, so many kinds at most.
pub(super) fn next_card(ui: &mut egui::Ui, checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Option<ChecklistAction>
{
    let Some(way) = narrowed.way else
    {
        return nearest_card(ui, checklist, narrowed, most);
    };
    return ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let action = route_card(ui, checklist, way);
        let most = most.saturating_sub(way.rows()).max(LEAST_KINDS);
        return nearest_card(ui, checklist, narrowed, most).or(action);
    }).inner;
}

/// The card with so many kinds at most; nothing while the places of the items are read.
fn nearest_card(ui: &mut egui::Ui, checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Option<ChecklistAction>
{
    let nearest = kept_nearest(checklist, narrowed);
    let Nearest { items: nearest, is_by_distance, all, at_risk } = nearest.as_ref().as_ref()?;
    let (is_by_distance, all) = (*is_by_distance, *all);
    let kinds = next_items(nearest, narrowed.goals, checklist.report.story.as_ref());
    if kinds.is_empty()
    {
        return None;
    }
    // A shop has no part in what the list is narrowed to.
    let is_whole = !narrowed.counted_only && narrowed.region.is_none() && narrowed.character.is_none();
    let shops = if is_whole { checklist.venues.open_now(&checklist.report) } else { Vec::new() };
    let shops = worth_a_visit(shops, if most >= ROOM_FOR_SHOPS { MOST_SHOPS } else { 1 });
    let most = if shops.is_empty() { most } else { most.saturating_sub(shops.len()).max(LEAST_KINDS) };
    let mut action = None;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let route_words = match ui.available_width()
        {
            width if width >= WHOLE_BUTTON => "Plan a route",
            width if width >= SHORT_BUTTON => "Route",
            _ => "",
        };
        ui.horizontal(|ui| {
            heading(ui, Icon::Locate, &hints::story::NEXT_UP);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let whole_list = ui.button(format!("All {}", thousands(all))).explained(&hints::story::ALL_NOW);
                if whole_list.clicked()
                {
                    action = Some(if is_by_distance { ChecklistAction::ListNearest } else { ChecklistAction::List(ChecklistFilter::Now) });
                }
                if let Some(wish) = route_menu(ui, checklist, (nearest, &kinds), route_words)
                {
                    action = Some(ChecklistAction::PlanRoute(wish));
                }
            });
        });
        if at_risk.as_ref().is_some_and(|at_risk| return at_risk.show(ui).clicked())
        {
            action = Some(ChecklistAction::List(ChecklistFilter::Ending));
        }
        if is_by_distance
        {
            ui.label(theme::muted(ui, caption(&kinds, checklist.from_where()))).explained(&hints::story::NEAREST_FROM);
        }
        else
        {
            ui.label(theme::muted(ui, hints::story::NEXT_ANYWHERE.name)).explained(&hints::story::NEXT_ANYWHERE);
        }
        let goals = kinds.iter().take(most).filter(|next| return next.is_goal).count();
        let others = kinds.iter().take(most).skip(goals);
        let mut words = TurnWords::of(others.map(|next| return (next.turn, next.item.standing.as_ref())));
        for (at, next) in kinds.iter().take(most).enumerate()
        {
            let head = match at
            {
                0 if goals > 0 => Some(Said::from(&hints::story::NEXT_GOALS)),
                _ if at < goals => None,
                _ =>
                {
                    let of_turn = match next.turn
                    {
                        Turn { is_in_vain: true, .. } => &hints::story::NEXT_IN_VAIN,
                        Turn { is_extra: true, .. } => &hints::story::NEXT_EXTRA,
                        Turn { is_better_later: true, .. } => &hints::story::NEXT_LATER,
                        _ => &hints::story::NEXT_SHORT,
                    };
                    let is_after_goals = goals > 0 && at == goals;
                    words.before(next.turn).map(|words| return of_turn.named(words)).or(is_after_goals.then_some(Said::from(&hints::story::NEXT_OTHERS)))
                }
            };
            if let Some(said) = head
            {
                ui.add_space(6.0);
                ui.label(theme::muted(ui, said.name())).explained(said);
            }
            let row = next_row(ui, checklist, next);
            let (category, item) = (next.item.category_id.clone(), next.item.id.clone());
            if row.clicked()
            {
                let has_place = is_by_distance || checklist.is_on_map(&category, &item);
                action = Some(if has_place { ChecklistAction::ShowOnMap { category, item } } else { ChecklistAction::ListRegion(WantedList { region: None, category: Some(category) }) });
            }
            else if row.hovered()
            {
                action.get_or_insert(ChecklistAction::Point(MarkerKey { category, item }));
            }
        }
        if !shops.is_empty()
        {
            ui.add_space(6.0);
            ui.label(theme::muted(ui, hints::story::NEXT_SHOP.name)).explained(&hints::story::NEXT_SHOP);
        }
        for shop in &shops
        {
            if shop_row(ui, checklist, shop).clicked()
            {
                let (category, item) = shop.first;
                action = Some(ChecklistAction::ShowOnMap { category: category.to_string(), item: item.to_string() });
            }
        }
    });
    return action;
}

/// A shop nearby with something left to buy.
fn shop_row(ui: &mut egui::Ui, checklist: &Checklist, shop: &OpenVenue<'_>) -> egui::Response
{
    let (colors, small) = (colors(ui), small_font());
    let (category, item) = shop.first;
    let away = distance_in_words(shop.away, checklist.is_in_metres);
    let costs = shop.costs.as_ref().map(ShoppingList::sum_in_words);
    let things = format!("{} to buy", thousands(shop.things));
    let reach = match shop.within_reach()
    {
        reach if reach >= shop.things => None,
        0 => Some("too dear now".to_string()),
        reach => Some(format!("money for {}", thousands(reach))),
    };
    let below = [Some(things), costs.clone(), reach].into_iter().flatten().map(|words| return Piece::new(words, &small, colors.muted));
    let row = ItemRow {
        sign: sign_of_item(checklist, category, item, When::Now),
        name: shop.name,
        person: None,
        below: below.collect(),
        end: away.unwrap_or_default(),
        end_color: colors.muted,
        is_open: None,
    };
    let told = shop.costs.as_ref().map_or_else(String::new, |list| return format!("\n{}", as_sentence(&list.in_words())));
    return row.show(ui).explained(hints::story::NEXT_SHOP.named(shop.name).now(format!("The nearest one is in {}{told}", shop.place)));
}

/// One kind with its nearest item.
fn next_row(ui: &mut egui::Ui, checklist: &Checklist, next: &NextItem<'_>) -> egui::Response
{
    let item = next.item;
    let (colors, small) = (colors(ui), small_font());
    let distance = item.place.as_ref().and_then(|place| return place.distance);
    let away = distance.and_then(|distance| return distance_in_words(distance, checklist.is_in_metres));

    // What presses comes first; what does not fit beside it is left out.
    // Somebody else than the one who is played is to be changed to first.
    let near = item.place.as_ref().and_then(|place| return place.near.as_deref());
    let hint = item.standing.as_ref().and_then(|standing| {
        let color = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
        return Some(Piece::new(standing.hint()?, &small, color));
    });
    let mut below: Vec<Piece> = hint.into_iter().collect();
    let shortage = item.standing.as_ref().and_then(shortage_beside_an_ending);
    below.extend(shortage.map(|words| return Piece::new(words, &small, colors.muted)));
    below.extend(near.map(|name| return Piece::new(format!("Near {name}"), &small, colors.muted)));
    below.push(Piece::new(&item.category, &small, colors.muted));
    let worth = item.worth.and_then(|worth| return worth.of_one_in_brief());
    below.extend(worth.map(|worth| return Piece::new(worth, &small, colors.muted)));
    if next.others > 0
    {
        below.push(Piece::new(format!("{} more", next.others), &small, colors.faint));
    }
    let row = ItemRow {
        sign: sign_of_item(checklist, &item.category_id, &item.id, When::Now),
        name: &item.name,
        person: item.person.as_deref(),
        below,
        end: away.clone().unwrap_or_default(),
        end_color: colors.muted,
        is_open: None,
    };
    return row.show(ui).explained_by(|ui| about_next(ui, next, away.as_deref(), checklist.from_where()));
}

/// The card of a row: the item, how far it is, and what else of its kind can be done now.
fn about_next(ui: &mut egui::Ui, next: &NextItem<'_>, away: Option<&str>, from: &str)
{
    let item = next.item;
    title_of_card(ui, &item.name);
    facts_of_item(ui, item.standing.as_ref(), item.worth.as_ref());
    let ink = colors(ui).text;
    if let Some(away) = away
    {
        row(ui, "Distance", |ui| value(ui, &format!("{away} in a straight line from {from}"), ink));
    }
    if next.others > 0
    {
        row(ui, "Of its kind", |ui| value(ui, &format!("{} more of {} can be done now", next.others, item.category), ink));
    }
    hint_below(ui, &hints::story::NEXT_ITEM);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::first_of_kind::tests::too_hard;
    use crate::capabilities::world_map::MarkerState;

    fn ending() -> Ending
    {
        return Ending {
            key: "missions/last".to_string(),
            name: "Last".to_string(),
            decided_in: None,
            away: 2,
            missions: 2,
            at_any_time: false,
            again_after: Vec::new(),
            takes_back: false,
            then: None,
        };
    }

    fn listed(kind: &str, is_needed: bool) -> ListedItem
    {
        return ListedItem {
            category_id: kind.to_string(),
            category: kind.to_string(),
            id: kind.to_string(),
            name: kind.to_string(),
            state: MarkerState::Missing,
            place: None,
            is_needed: Some(is_needed),
            worth: None,
            hint: String::new(),
            standing: None,
            person: None,
            characters: Vec::new(),
        };
    }

    #[test]
    fn what_the_player_goes_for_comes_first()
    {
        let item = listed;
        let nearest = [item("races", true), item("jumps", false), item("tags", true), item("jumps", false), item("gyms", true)];
        let kinds = |goals: &[&str]| {
            let goals = goals.iter().map(|goal| return (*goal).to_string()).collect();
            return next_items(&nearest, &goals, None).iter().map(|next| return (next.item.name.clone(), next.others)).collect::<Vec<_>>();
        };
        let named = |kinds: [(&str, usize); 4]| return kinds.map(|(name, others)| return (name.to_string(), others)).to_vec();
        assert_eq!(kinds(&[]), named([("races", 0), ("tags", 0), ("gyms", 0), ("jumps", 1)]));
        assert_eq!(kinds(&["jumps", "gyms", "of another game"]), named([("gyms", 0), ("jumps", 1), ("races", 0), ("tags", 0)]));
    }

    #[test]
    fn a_save_that_does_not_say_where_the_player_is_still_has_something_next()
    {
        assert_eq!(grouping_of(true, true), Some(ChecklistGrouping::Nearest));
        assert_eq!(grouping_of(false, true), Some(ChecklistGrouping::Category));
        assert_eq!(grouping_of(false, false), None, "the places are still read");
    }

    #[test]
    fn what_is_soon_lost_is_counted_and_a_pause_or_a_far_end_is_not()
    {
        let ends = |away: usize, is_pause: bool| {
            let again_after = if is_pause { vec!["Later on".to_string()] } else { Vec::new() };
            let ending = Ending { away, missions: away, again_after, ..ending() };
            let standing = ItemStanding { availability: Availability::Now { ends: Some(ending) }, ..too_hard() };
            return ListedItem { standing: Some(standing), ..listed("jumps", true) };
        };
        let items = [ends(3, false), ends(1, false), ends(0, true), ends(90, false), listed("tags", true)];
        let at_risk = AtRisk::among(items.iter()).expect("two are");
        assert_eq!((at_risk.count, at_risk.first.away), (2, 1));
        assert!(AtRisk::among([ends(90, false), listed("tags", true)].iter()).is_none());
    }

    #[test]
    fn what_ends_says_the_missing_skill_too()
    {
        let ends = ItemStanding { availability: Availability::Now { ends: Some(ending()) }, ..too_hard() };
        assert_eq!(ends.hint().as_deref(), Some("until “Last”"));
        assert_eq!(shortage_beside_an_ending(&ends).as_deref(), Some("train Driving first"));
        assert_eq!(shortage_beside_an_ending(&too_hard()), None, "its hint says it already");
    }
}
