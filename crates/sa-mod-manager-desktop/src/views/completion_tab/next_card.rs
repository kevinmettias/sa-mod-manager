//! What to do next, beside the checklist: of each kind of thing that can be done
//! now the one that is nearest to where the player is, and a route through
//! all of them.

use eframe::egui;
use super::ChecklistAction;
use super::item_row::{ItemRow, about_item, sign_of_item, small_font};
use super::route_card::{PlannedWay, route_card};
use super::route_wish::route_menu;
use super::listing::{ListedItem, ListingRequest, listed_groups};
use super::super::cards::{CARD_GAP, card, heading};
use super::super::compact_text::{Piece, distance_in_words};
use super::super::first_of_kind::{Turn, TurnWords, first_of_each_kind};
use super::super::icons::Icon;
use super::super::state_marks::availability_color;
use super::sections::When;
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, MarkerKey};
use crate::capabilities::progress::{Availability, ItemStanding};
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

/// Below a route there are still so many kinds.
const LEAST_KINDS: usize = 3;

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
fn next_items<'l>(nearest: &'l [ListedItem], goals: &BTreeSet<String>) -> Vec<NextItem<'l>>
{
    let things = nearest.iter().map(|item| return (item.category_id.as_str(), Turn::of(item.standing.as_ref(), item.is_needed)));
    let firsts = first_of_each_kind(things).into_iter();
    let next = firsts.filter_map(|first| {
        let item = nearest.get(first.at)?;
        return Some(NextItem { item, others: first.others, turn: first.turn, is_goal: goals.contains(&item.category_id) });
    });
    let (mut goals, others): (Vec<NextItem<'l>>, Vec<NextItem<'l>>) = next.partition(|next| return next.is_goal);
    goals.extend(others);
    return goals;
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

/// Everything with a place that can be done now, the nearest first, and how much can be done now
/// with what has none: so much the whole list then shows.
fn nearest_first(checklist: &Checklist, narrowed: Narrowed<'_>) -> Option<(Vec<ListedItem>, usize)>
{
    let request = ListingRequest {
        grouping: ChecklistGrouping::Nearest,
        filter: ChecklistFilter::Now.where_told(checklist.report.story.is_some()),
        counted_only: narrowed.counted_only,
        region: narrowed.region,
        character: narrowed.character,
        search: "",
    };
    let groups = listed_groups(checklist, &request);
    let all = groups.iter().map(|group| return group.items.len()).sum();
    return groups.into_iter().next().map(|group| return (group.items, all));
}

/// What the card lists with so many kinds at most, for a map to mark.
pub(super) fn nearest_of_each_kind(checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Vec<MarkerKey>
{
    let (items, _) = nearest_first(checklist, narrowed).unwrap_or_default();
    return next_items(&items, narrowed.goals).iter().take(most).map(|next| return next.item.key()).collect();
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

/// The card with so many kinds at most; nothing while no place of an item is known.
fn nearest_card(ui: &mut egui::Ui, checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Option<ChecklistAction>
{
    let (nearest, all) = nearest_first(checklist, narrowed)?;
    let kinds = next_items(&nearest, narrowed.goals);
    if kinds.is_empty()
    {
        return None;
    }
    let mut action = None;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let whole_button = ui.available_width() >= WHOLE_BUTTON;
        ui.horizontal(|ui| {
            heading(ui, Icon::Locate, "Next up");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let whole_list = ui.button(format!("All {all}")).on_hover_text("List everything that can be done now by its distance");
                if whole_list.clicked()
                {
                    action = Some(ChecklistAction::ListNearest);
                }
                if let Some(wish) = route_menu(ui, checklist, (&nearest, &kinds), whole_button)
                {
                    action = Some(ChecklistAction::PlanRoute(wish));
                }
            });
        });
        ui.label(theme::muted(ui, format!("Nearest of its kind to {}", checklist.from_where())));
        let goals = kinds.iter().take(most).filter(|next| return next.is_goal).count();
        let others = kinds.iter().take(most).skip(goals);
        let mut words = TurnWords::of(others.map(|next| return (next.turn, next.item.standing.as_ref())));
        for (at, next) in kinds.iter().take(most).enumerate()
        {
            let head = match at
            {
                0 if goals > 0 => Some("Your goals"),
                _ if at < goals => None,
                _ => words.before(next.turn).or((goals > 0 && at == goals).then_some("Besides your goals")),
            };
            if let Some(words) = head
            {
                ui.add_space(6.0);
                ui.label(theme::muted(ui, words));
            }
            let row = next_row(ui, checklist, next);
            let (category, item) = (next.item.category_id.clone(), next.item.id.clone());
            if row.clicked()
            {
                action = Some(ChecklistAction::ShowOnMap { category, item });
            }
            else if row.hovered()
            {
                action.get_or_insert(ChecklistAction::Point(MarkerKey { category, item }));
            }
        }
    });
    return action;
}

/// One kind with its nearest item.
fn next_row(ui: &mut egui::Ui, checklist: &Checklist, next: &NextItem<'_>) -> egui::Response
{
    let item = next.item;
    let (colors, small) = (colors(ui), small_font());
    let distance = item.place.as_ref().and_then(|place| return place.distance);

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
    below.extend(worth.map(|worth| return Piece::new(worth, &small, colors.done)));
    if next.others > 0
    {
        below.push(Piece::new(format!("{} more", next.others), &small, colors.faint));
    }
    let row = ItemRow {
        sign: sign_of_item(checklist, &item.category_id, &item.id, When::Now),
        name: &item.name,
        person: item.person.as_deref(),
        below,
        end: distance.and_then(|distance| return distance_in_words(distance, checklist.is_in_metres)).unwrap_or_default(),
        end_color: colors.muted,
        is_open: None,
    };
    return row.show(ui).on_hover_ui(|ui| about_item(ui, &item.name, item.standing.as_ref(), item.worth.as_ref()));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::first_of_kind::tests::too_hard;
    use crate::capabilities::progress::Ending;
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
            then: None,
        };
    }

    #[test]
    fn what_the_player_goes_for_comes_first()
    {
        let item = |kind: &str, is_needed: bool| {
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
        };
        let nearest = [item("races", true), item("jumps", false), item("tags", true), item("jumps", false), item("gyms", true)];
        let kinds = |goals: &[&str]| {
            let goals = goals.iter().map(|goal| return (*goal).to_string()).collect();
            return next_items(&nearest, &goals).iter().map(|next| return (next.item.name.clone(), next.others)).collect::<Vec<_>>();
        };
        let named = |kinds: [(&str, usize); 4]| return kinds.map(|(name, others)| return (name.to_string(), others)).to_vec();
        assert_eq!(kinds(&[]), named([("races", 0), ("tags", 0), ("gyms", 0), ("jumps", 1)]));
        assert_eq!(kinds(&["jumps", "gyms", "of another game"]), named([("gyms", 0), ("jumps", 1), ("races", 0), ("tags", 0)]));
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
