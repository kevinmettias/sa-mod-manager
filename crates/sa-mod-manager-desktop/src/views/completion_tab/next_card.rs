//! What to do next, beside the checklist: of each kind of thing that can be done
//! now the one that is nearest to where the player saved, and a route through
//! all of them.

use eframe::egui::{self, CornerRadius, Rect, Vec2, pos2, vec2};
use super::ChecklistAction;
use super::listing::{ListedItem, ListingRequest, listed_groups};
use super::super::cards::{card, heading};
use super::super::compact_text::{Piece, distance_in_words, fits_in, line_of_pieces, with_its_end};
use super::super::fact_table::{HINT_WIDTH, fact_table};
use super::super::first_of_kind::first_of_each_kind;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::state_marks::{CategoryLook, availability_color};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, MarkerKey};
use crate::capabilities::progress::{Availability, ItemStanding};

const ROW_HEIGHT: f32 = 44.0;
const TILE_SIDE: f32 = 28.0;

/// What the checklist is narrowed to, which holds here too.
#[derive(Clone, Copy)]
pub(super) struct Narrowed<'a>
{
    pub(super) counted_only: bool,
    pub(super) region: Option<&'a str>,
    pub(super) character: Option<&'a str>,
}

/// The nearest item of one kind.
struct NextItem<'a>
{
    item: &'a ListedItem,
    /// How many others of its category can be done now.
    others: usize,
    /// Neither money nor skill is missing for it.
    is_within_reach: bool,
}

fn next_items(nearest: &[ListedItem]) -> Vec<NextItem<'_>>
{
    let things = nearest.iter().map(|item| return (item.category_id.as_str(), item.standing.as_ref()));
    let firsts = first_of_each_kind(things).into_iter();
    return firsts.filter_map(|first| return Some(NextItem { item: nearest.get(first.at)?, others: first.others, is_within_reach: first.is_within_reach })).collect();
}

/// The words over the kinds that nothing can be done of yet. They stand at the end
/// of the list, where the distances begin anew.
fn what_is_short<'s>(standings: impl Iterator<Item = &'s ItemStanding>) -> Option<&'static str>
{
    let (mut needs_training, mut needs_money) = (false, false);
    for standing in standings.filter(|standing| return !standing.is_within_reach())
    {
        needs_training |= !standing.facts.training.is_empty();
        needs_money |= standing.facts.price.as_ref().is_some_and(|price| return price.missing().is_some());
    }
    return match (needs_training, needs_money)
    {
        (true, true) => Some("After some training or money"),
        (true, false) => Some("After some training"),
        (false, true) => Some("With more money"),
        (false, false) => None,
    };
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

/// Everything that can be done now, the nearest first.
fn nearest_first(checklist: &Checklist, narrowed: Narrowed<'_>) -> Option<Vec<ListedItem>>
{
    let request = ListingRequest {
        grouping: ChecklistGrouping::Nearest,
        filter: ChecklistFilter::Now.where_told(checklist.report.story.is_some()),
        counted_only: narrowed.counted_only,
        region: narrowed.region,
        character: narrowed.character,
        search: "",
    };
    return listed_groups(checklist, &request).pop().map(|group| return group.items);
}

/// What the card lists with so many kinds at most, for a map to mark.
pub(super) fn nearest_of_each_kind(checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Vec<MarkerKey>
{
    let items = nearest_first(checklist, narrowed).unwrap_or_default();
    return next_items(&items).iter().take(most).map(|next| return next.item.key()).collect();
}

/// The card with so many kinds at most; nothing while no place of an item is known.
pub(super) fn next_card(ui: &mut egui::Ui, checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Option<ChecklistAction>
{
    let nearest = nearest_first(checklist, narrowed)?;
    let kinds = next_items(&nearest);
    if kinds.is_empty()
    {
        return None;
    }
    let all = nearest.len();
    let mut action = None;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            heading(ui, Icon::Locate, "Next up");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let whole_list = ui.button(format!("All {all}")).on_hover_text("List everything that can be done now by its distance");
                if whole_list.clicked()
                {
                    action = Some(ChecklistAction::ListNearest);
                }
            });
        });
        let is_start = checklist.players.iter().all(|player| return player.is_start);
        let from = if is_start { "where the game goes on" } else { "where you saved" };
        ui.label(theme::muted(ui, format!("Nearest of its kind to {from}")));
        let mut short = what_is_short(kinds.iter().take(most).filter_map(|next| return next.item.standing.as_ref()));
        for next in kinds.iter().take(most)
        {
            if let Some(words) = short.take_if(|_| return !next.is_within_reach)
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
        ui.add_space(4.0);
        let route = labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain);
        if route.on_hover_text("Open the map with a way through them. What needs more money or skill than you have stays out of it").clicked()
        {
            action = Some(ChecklistAction::PlanRoute);
        }
    });
    return action;
}

/// One kind with its nearest item.
fn next_row(ui: &mut egui::Ui, checklist: &Checklist, next: &NextItem<'_>) -> egui::Response
{
    let item = next.item;
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}: show on the map", item.name)));
    if !ui.is_rect_visible(row)
    {
        return response;
    }
    let colors = colors(ui);
    // The rows reach a little beyond the words above them, so that the words stand in one line.
    let plate = row.expand2(vec2(6.0, 0.0));
    let near = ui.ctx().animate_bool(response.id, response.hovered() || response.has_focus());
    ui.painter().rect_filled(plate, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered.gamma_multiply(near));

    let tile = Rect::from_center_size(pos2(row.left() + TILE_SIDE / 2.0, row.center().y), Vec2::splat(TILE_SIDE));
    if let Some(category) = checklist.data.progress.categories.iter().position(|category| return category.id == item.category_id)
    {
        let symbol = checklist.symbols.get(&item.category_id).map(String::as_str);
        CategoryLook::new(category, symbol).paint_tile(ui.painter(), tile);
    }

    let small = egui::FontId::proportional(theme::SMALL_SIZE);
    let distance = item.place.as_ref().and_then(|place| return place.distance);
    let distance = distance.and_then(|distance| return distance_in_words(distance, checklist.is_in_metres)).unwrap_or_default();
    let distance = ui.painter().layout_no_wrap(distance, theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.muted);
    let (left, right) = (tile.right() + 11.0, row.right() - distance.size().x);
    let line = |job: egui::text::LayoutJob, room: f32| {
        let mut job = job;
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        return ui.fonts(|fonts| return fonts.layout_job(job));
    };
    let format = |font: &egui::FontId, color: egui::Color32| return egui::TextFormat::simple(font.clone(), color);

    let mut name = egui::text::LayoutJob::default();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let words = ui.fonts(|fonts| return with_its_end(&item.name, fits_in(fonts, &font, right - left - 10.0)));
    name.append(&words, 0.0, format(&font, colors.text));
    if let Some(person) = &item.person
    {
        name.append(person, 8.0, format(&small, colors.muted));
    }
    let name = line(name, right - 10.0 - left);

    // What presses comes first; what does not fit beside it is left out.
    let hint = item.standing.as_ref().and_then(|standing| {
        let color = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
        return Some(Piece::new(standing.hint()?, &small, color));
    });
    let mut pieces: Vec<Piece> = hint.into_iter().collect();
    let shortage = item.standing.as_ref().and_then(shortage_beside_an_ending);
    pieces.extend(shortage.map(|words| return Piece::new(words, &small, colors.muted)));
    pieces.push(Piece::new(&item.category, &small, colors.muted));
    if next.others > 0
    {
        pieces.push(Piece::new(format!("{} more", next.others), &small, colors.faint));
    }
    let below = ui.fonts(|fonts| {
        let line = line_of_pieces(fonts, row.right() - left, 9.0, &pieces);
        return fonts.layout_job(line);
    });

    let painter = ui.painter();
    painter.galley(pos2(left, row.center().y - 1.0 - name.size().y), name, colors.text);
    painter.galley(pos2(left, row.center().y + 1.0), below, colors.muted);
    painter.galley(pos2(right, row.center().y - 3.0 - distance.size().y), distance, colors.muted);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    return response.on_hover_ui(|ui| {
        ui.set_width(HINT_WIDTH);
        ui.label(theme::strong(ui, &item.name, theme::BODY_SIZE));
        if let Some(standing) = item.standing.as_ref().filter(|standing| return standing.says_more())
        {
            fact_table(ui, standing, |_| return false);
        }
        ui.label(theme::muted(ui, "Click to see it on the map"));
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::first_of_kind::tests::too_hard;
    use crate::capabilities::progress::Ending;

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
    fn what_has_to_be_trained_for_stands_under_words_that_say_so()
    {
        let hard = too_hard();
        let easy = ItemStanding { facts: crate::capabilities::progress::Facts::default(), ..too_hard() };
        assert_eq!(what_is_short([&easy, &hard].into_iter()), Some("After some training"));
        assert_eq!(what_is_short([&easy].into_iter()), None, "nothing is missing, so nothing is said");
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
