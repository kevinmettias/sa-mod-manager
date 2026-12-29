//! What is at the place of a card, where that is more than one thing: what is left first,
//! and what is done in one line that opens, for it only takes room from the map.

use eframe::egui::{self, CornerRadius, pos2, vec2};
use super::standing_words;
use super::super::MapAction;
use super::super::category_list::shortened_line;
use super::super::hover_card::own_part;
use super::super::markers::look_of_marker;
use super::super::place::Place;
use super::super::super::cards::paint_fold_mark;
use super::super::super::compact_text::as_sentence;
use super::super::super::hint::Explained;
use super::super::super::hints::marker_card as hints;
use super::super::super::scroll_fade::show_faded_in_card;
use super::super::super::state_marks::Standing;
use super::super::super::super::theme::{self, colors};
use super::super::super::super::window::{MarkerKey, ShownMap};
use crate::capabilities::world_map::{MapMarker, MarkerState};

const ITEM_ROW: f32 = 28.0;

/// Where the mark of a row stands, and where its words begin.
const MARK_AT: f32 = 15.0;
const WORDS_AT: f32 = 32.0;

/// Fewer done ones are as short as the line for them.
const LEAST_FOLDED: usize = 2;

type Items<'m> = Vec<(usize, &'m MapMarker)>;

/// What is listed at once, and what is done and folded away. Where nothing is left, or
/// next to nothing is done, all of it is listed in its order.
fn parts<'m>(items: &[(usize, &'m MapMarker)]) -> (Items<'m>, Items<'m>)
{
    let (done, left): (Items<'m>, Items<'m>) = items.iter().copied().partition(|(_, item)| return item.state == MarkerState::Done);
    return if left.is_empty() || done.len() < LEAST_FOLDED { (items.to_vec(), Vec::new()) } else { (left, done) };
}

/// The items at the place, each to select. The one that was selected last is in sight.
pub(super) fn place_items(ui: &mut egui::Ui, map: &ShownMap, place: &Place<'_>, selected: &MapMarker, height: f32) -> Option<MapAction>
{
    let mut action = None;
    let name = place.name(selected);
    let is_of_one_category = place.is_of_one_category();
    let shown_last = ui.id().with("map_place_items_shown");
    let key = MarkerKey::of(selected);
    let is_new = !ui.is_sizing_pass() && ui.data(|data| return data.get_temp::<MarkerKey>(shown_last)).as_ref() != Some(&key);
    let (listed, done) = parts(&place.items);
    let fold = egui::Id::new(("map_place_done", place.items.first().map(|(index, _)| return *index)));
    let has_selected = done.iter().any(|(_, item)| return std::ptr::eq(*item, selected));
    let mut is_open = ui.data(|data| return data.get_temp::<bool>(fold)).unwrap_or(false) || (is_new && has_selected);
    show_faded_in_card(ui, egui::ScrollArea::vertical().id_salt("map_place_items").max_height(height), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        let mut list = |ui: &mut egui::Ui, items: &Items<'_>| {
            let mut headed: Option<&str> = None;
            for (index, item) in items
            {
                // The same name in two categories: these tell them apart, and are the names here.
                let is_twin = place.items.iter().any(|(_, other)| return other.item_name == item.item_name && other.category != item.category);
                if !is_of_one_category && !is_twin && headed != Some(item.category.as_str())
                {
                    headed = Some(&item.category);
                    ui.add_space(3.0);
                    let category = map.category_name(&item.category);
                    let words = ui.label(egui::RichText::new(category).size(theme::TINY_SIZE).color(colors(ui).faint));
                    words.explained(hints::PLACE_KIND.named(category));
                }
                let is_selected = std::ptr::eq(*item, selected);
                let text = if is_twin { map.category_name(&item.category) } else { own_part(&item.item_name, name) };
                let row = item_row(ui, map, item, text, is_selected);
                let row = row.explained(hints::PLACE_ITEM.named(&item.item_name).now(as_sentence(&standing_words(item))));
                if is_selected && is_new
                {
                    // One more on either side says that the list goes on.
                    ui.scroll_to_rect(row.rect.expand2(vec2(0.0, ITEM_ROW)), None);
                }
                if row.clicked()
                {
                    action = Some(MapAction::Select(*index));
                }
            }
        };
        list(ui, &listed);
        if !done.is_empty()
        {
            if done_row(ui, done.len(), fold, is_open).explained(&hints::PLACE_DONE).clicked()
            {
                is_open = !is_open;
            }
            if is_open
            {
                list(ui, &done);
            }
        }
    });
    ui.data_mut(|data| {
        data.insert_temp(fold, is_open);
        if is_new
        {
            data.insert_temp(shown_last, key);
        }
    });
    return action;
}

/// A row to click, lit under the pointer.
fn row(ui: &mut egui::Ui, text: &str, is_selected: bool) -> (egui::Rect, egui::Response)
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_ROW), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_selected, text));
    let colors = colors(ui);
    if is_selected || response.hovered() || response.has_focus()
    {
        let fill = if is_selected { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    return (row, response);
}

fn words(ui: &egui::Ui, row: egui::Rect, text: &str, ink: egui::Color32)
{
    let galley = shortened_line(ui, text, row.width() - WORDS_AT - 8.0, ink);
    ui.painter().galley(pos2(row.left() + WORDS_AT, row.center().y - galley.size().y / 2.0), galley, ink);
}

fn item_row(ui: &mut egui::Ui, map: &ShownMap, item: &MapMarker, text: &str, is_selected: bool) -> egui::Response
{
    let (row, response) = row(ui, text, is_selected);
    look_of_marker(map, item).paint_marker(ui.painter(), pos2(row.left() + MARK_AT, row.center().y), 8.0, Standing::of(item));
    words(ui, row, text, if item.state == MarkerState::Done { colors(ui).muted } else { colors(ui).text });
    return response;
}

/// The line that stands for what is done.
fn done_row(ui: &mut egui::Ui, count: usize, fold: egui::Id, is_open: bool) -> egui::Response
{
    let text = format!("{count} done");
    let (row, response) = row(ui, &text, false);
    let ink = if response.hovered() { colors(ui).text } else { colors(ui).muted };
    let openness = ui.ctx().animate_bool(fold.with("open"), is_open);
    paint_fold_mark(ui.painter(), pos2(row.left() + MARK_AT, row.center().y), openness, ink);
    words(ui, row, &text, ink);
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::super::window::sample_map;

    /// The first marker of the sample again and again, in these states and at one place.
    fn map_with(states: &[MarkerState]) -> ShownMap
    {
        let mut map = sample_map();
        let first = map.model.markers.first().expect("a marker").clone();
        let markers = states.iter().enumerate().map(|(index, state)| {
            let mut marker = first.clone();
            (marker.state, marker.item_id, marker.item_name) = (*state, format!("item-{index}"), format!("Item {index}"));
            return marker;
        });
        map.model.markers = markers.collect();
        return map;
    }

    #[test]
    fn what_is_done_is_folded_away_where_something_is_left()
    {
        use MarkerState::{Done, Missing};
        let counts = |states: &[MarkerState]| {
            let map = map_with(states);
            let place = Place::of(&map, map.model.markers.first().expect("a marker"));
            let (listed, done) = parts(&place.items);
            return (listed.iter().map(|(index, _)| return *index).collect::<Vec<_>>(), done.len());
        };
        assert_eq!(counts(&[Done, Done, Missing, Done, Missing]), (vec![2, 4], 3));
        assert_eq!(counts(&[Done, Missing, Missing]), (vec![0, 1, 2], 0), "a single one is as short as a line for it");
        assert_eq!(counts(&[Done, Done, Done]), (vec![0, 1, 2], 0), "nothing is left to stand before them");
    }

    #[test]
    fn a_done_item_that_is_selected_is_in_sight_and_can_be_folded_away()
    {
        use MarkerState::{Done, Missing};
        let map = map_with(&[Done, Done, Done, Missing]);
        let context = egui::Context::default();
        let height = |selected: usize, events: Vec<egui::Event>| {
            let mut height = 0.0;
            let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let marker = map.model.markers.get(selected).expect("a marker");
                    let shown = ui.scope(|ui| return place_items(ui, &map, &Place::of(&map, marker), marker, 400.0));
                    height = shown.response.rect.height();
                });
            });
            return height;
        };
        // The first frame does not know yet how large the letters are.
        let _ = height(3, Vec::new());
        assert!((height(3, Vec::new()) - 2.0 * ITEM_ROW).abs() < 4.0, "one is left, and a line for the others");
        let _ = height(0, Vec::new());
        assert!((height(0, Vec::new()) - 5.0 * ITEM_ROW).abs() < 8.0, "all of them, with the one that is selected");
        let at = pos2(60.0, 8.0 + 1.5 * ITEM_ROW);
        let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
        let _ = height(0, vec![egui::Event::PointerMoved(at)]);
        let _ = height(0, vec![button(true)]);
        let _ = height(0, vec![button(false)]);
        assert!((height(0, Vec::new()) - 2.0 * ITEM_ROW).abs() < 4.0, "a click on the line folds them away");
    }
}
