//! What to do next, beside the checklist: of each kind of thing that can be done
//! now the one that is nearest to where the player saved, and a route through
//! all of them.

use eframe::egui::{self, CornerRadius, Rect, Vec2, pos2, vec2};
use super::ChecklistAction;
use super::listing::{ListedItem, ListingRequest, listed_groups};
use super::super::cards::{card, heading};
use super::super::compact_text::distance_in_words;
use super::super::fact_table::{HINT_WIDTH, fact_table};
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::state_marks::{CategoryLook, availability_color};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping};

const ROW_HEIGHT: f32 = 44.0;
const TILE_SIDE: f32 = 28.0;

/// What the checklist is narrowed to, which holds here too.
#[derive(Clone, Copy)]
pub(super) struct Narrowed<'a>
{
    pub(super) counted_only: bool,
    pub(super) region: Option<&'a str>,
}

/// The nearest item of one kind.
struct NextItem<'a>
{
    item: &'a ListedItem,
    /// How many others of its category can be done now.
    others: usize,
}

/// The first item of each category, in the order of the list.
fn first_of_each_kind(items: &[ListedItem]) -> Vec<NextItem<'_>>
{
    let mut firsts: Vec<NextItem<'_>> = Vec::new();
    for item in items
    {
        match firsts.iter_mut().find(|first| return first.item.category_id == item.category_id)
        {
            Some(first) => first.others = first.others.saturating_add(1),
            None => firsts.push(NextItem { item, others: 0 }),
        }
    }
    return firsts;
}

/// The card with so many kinds at most; nothing while no place of an item is known.
pub(super) fn next_card(ui: &mut egui::Ui, checklist: &Checklist, narrowed: Narrowed<'_>, most: usize) -> Option<ChecklistAction>
{
    let request = ListingRequest {
        grouping: ChecklistGrouping::Nearest,
        filter: ChecklistFilter::Now.where_told(checklist.report.story.is_some()),
        counted_only: narrowed.counted_only,
        region: narrowed.region,
        search: "",
    };
    let nearest = listed_groups(checklist, &request).pop()?;
    let kinds = first_of_each_kind(&nearest.items);
    if kinds.is_empty()
    {
        return None;
    }
    let all = nearest.items.len();
    let mut action = None;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            heading(ui, Icon::Locate, "Next up");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let whole_list = ui.small_button(format!("All {all}")).on_hover_text("List everything that can be done now by its distance");
                if whole_list.clicked()
                {
                    action = Some(ChecklistAction::ListNearest);
                }
            });
        });
        let is_start = checklist.players.iter().all(|player| return player.is_start);
        let from = if is_start { "where the game goes on" } else { "where you saved" };
        ui.label(theme::muted(ui, format!("Nearest of its kind to {from}")));
        for next in kinds.iter().take(most)
        {
            if next_row(ui, checklist, next)
            {
                action = Some(ChecklistAction::ShowOnMap { category: next.item.category_id.clone(), item: next.item.id.clone() });
            }
        }
        ui.add_space(4.0);
        let route = labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain);
        if route.on_hover_text(format!("Open the map with a way through all {all}")).clicked()
        {
            action = Some(ChecklistAction::PlanRoute);
        }
    });
    return action;
}

/// One kind with its nearest item. Returns whether it was clicked.
fn next_row(ui: &mut egui::Ui, checklist: &Checklist, next: &NextItem<'_>) -> bool
{
    let item = next.item;
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}: show on the map", item.name)));
    if !ui.is_rect_visible(row)
    {
        return response.clicked();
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
    // Without a scale a distance only orders the list; its figure says nothing.
    let distance = item.place.as_ref().and_then(|place| return place.distance).filter(|_| return checklist.is_in_metres);
    let distance = distance.map(|distance| return distance_in_words(distance, checklist.is_in_metres)).unwrap_or_default();
    let distance = ui.painter().layout_no_wrap(distance, theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.muted);
    let (left, right) = (tile.right() + 11.0, row.right() - distance.size().x);
    let line = |job: egui::text::LayoutJob, room: f32| {
        let mut job = job;
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        return ui.fonts(|fonts| return fonts.layout_job(job));
    };
    let format = |font: &egui::FontId, color: egui::Color32| return egui::TextFormat::simple(font.clone(), color);

    let mut name = egui::text::LayoutJob::default();
    name.append(&item.name, 0.0, format(&egui::TextStyle::Body.resolve(ui.style()), colors.text));
    if let Some(person) = &item.person
    {
        name.append(person, 8.0, format(&small, colors.muted));
    }
    let name = line(name, right - 10.0 - left);

    let mut below = egui::text::LayoutJob::default();
    // What presses comes first: the end of a long line is cut off.
    if let Some(standing) = &item.standing
        && let Some(hint) = standing.hint()
    {
        let color = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
        below.append(&hint, 0.0, format(&small, color));
    }
    let gap = if below.is_empty() { 0.0 } else { 9.0 };
    below.append(&item.category, gap, format(&small, colors.muted));
    if next.others > 0
    {
        below.append(&format!("{} more", next.others), 9.0, format(&small, colors.faint));
    }
    let below = line(below, row.right() - left);

    let painter = ui.painter();
    painter.galley(pos2(left, row.center().y - 1.0 - name.size().y), name, colors.text);
    painter.galley(pos2(left, row.center().y + 1.0), below, colors.muted);
    painter.galley(pos2(right, row.center().y - 3.0 - distance.size().y), distance, colors.muted);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = response.on_hover_ui(|ui| {
        ui.set_width(HINT_WIDTH);
        ui.label(theme::strong(ui, &item.name, theme::BODY_SIZE));
        if let Some(standing) = item.standing.as_ref().filter(|standing| return standing.says_more())
        {
            fact_table(ui, standing, |_| return false);
        }
        ui.label(theme::muted(ui, "Click to see it on the map"));
    });
    return response.clicked();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MarkerState;

    fn item(category: &str, name: &str) -> ListedItem
    {
        return ListedItem {
            category_id: category.to_string(),
            category: category.to_string(),
            id: name.to_string(),
            name: name.to_string(),
            state: MarkerState::Missing,
            place: None,
            is_needed: None,
            hint: String::new(),
            standing: None,
            person: None,
        };
    }

    #[test]
    fn each_kind_is_named_once_with_its_first_item()
    {
        let items = [item("jumps", "Quay"), item("races", "Harbour"), item("jumps", "Hill"), item("jumps", "Bridge")];
        let firsts: Vec<(&str, usize)> = first_of_each_kind(&items).iter().map(|next| return (next.item.name.as_str(), next.others)).collect();
        assert_eq!(firsts, [("Quay", 2), ("Harbour", 0)]);
    }
}
