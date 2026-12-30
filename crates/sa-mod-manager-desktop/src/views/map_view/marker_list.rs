//! The markers beside the map, as a list: clicking one goes to it.

use eframe::egui::{self, Color32, CornerRadius, pos2, vec2};
use crate::views::switch::switch_line;
use super::MapAction;
use super::category_list::{shortened_found, shortened_line, shortened_small, whole_words_found};
use super::card_beside::hint_beside;
use super::hover_card::{OPENS_CARD, click_line, item_facts};
use super::markers::look_of_marker;
use super::route_line::way_to;
use super::venue_list::found_venues;
use super::place::Place;
use super::pointed::light_row;
use super::super::found_words::{from_what_was_found, is_found_in};
use super::super::hint::Explained;
use super::super::hints::map_lists as hints;
use super::super::icons::Icon;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::state_marks::{Standing, availability_color, ending_ring, state_color};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::progress::ItemStanding;
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::{MapMarker, MarkerState};

pub(super) const ROW_HEIGHT: f32 = 42.0;

/// Half the size of the badge before a name.
pub(super) const BADGE: f32 = 11.0;
/// Half the size of the tick on it.
const TICK: f32 = 5.5;
/// Where the middle of the badge is in its row, and where the text begins.
pub(super) const BADGE_COLUMN: f32 = 8.0 + BADGE;
pub(super) const TEXT_COLUMN: f32 = BADGE_COLUMN + BADGE + 10.0;

/// Between what is said of a marker and where it is, and the least room worth
/// saying the latter in.
const HINT_GAP: f32 = 9.0;
const LEAST_PLACE: f32 = 48.0;

/// The markers the filters let through.
pub(super) fn marker_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let listed = listed_markers(panel, map);
    let mut pointed = None;
    let (venues, venue) = found_venues(ui, panel, map);
    if venues > 0 && listed.is_empty()
    {
        return venue;
    }
    ui.horizontal(|ui| {
        let count = if listed.len() == 1 { "1 marker".to_string() } else { format!("{} markers", listed.len()) };
        ui.label(theme::muted(ui, count)).explained(&hints::MARKER_COUNT);
        if !map.model.players.is_empty()
        {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let from = format!("Counted from {} outwards", map.from_where());
                switch_line(ui, &mut panel.nearest_first, "Nearest first").explained(hints::NEAREST_FIRST.now(from));
            });
        }
    });
    if listed.is_empty()
    {
        ui.add_space(theme::BODY_SIZE);
        ui.vertical_centered(|ui| {
            ui.label("No marker fits the search and the filters.").explained(&hints::NOTHING_FITS);
            if panel.is_filtered() && ui.button("Show every marker").explained(&hints::SHOW_EVERY_MARKER).clicked()
            {
                panel.clear_filters();
            }
        });
        return None;
    }
    let mut action = venue;
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_markers").auto_shrink([false, false]).min_scrolled_height(0.0);
    ui.spacing_mut().item_spacing.y = 1.0;
    let drawn = rows.show_rows(ui, ROW_HEIGHT, listed.len(), |ui, rows| {
        for index in listed.get(rows).unwrap_or_default()
        {
            let Some(marker) = map.model.markers.get(*index) else
            {
                continue;
            };
            let is_selected = panel.selected.as_ref().is_some_and(|key| return key.is(marker));
            let is_faded = panel.pins.hiding(marker).is_some();
            // The order is read off the distances, so they are shown with it.
            let distance = if panel.nearest_first { way_to(map, marker) } else { None };
            let look = RowLook {
                is_selected,
                is_faded,
                is_lit: panel.under_pointer.iter().any(|key| return key.is(marker)),
                is_news: false,
                end: distance.as_deref().map(|words| return (words, colors(ui).muted)),
                near: map.other_near(marker).filter(|_| return distance.is_some()),
                search: panel.search.trim(),
            };
            let row = marker_row(ui, map, marker, look);
            if row.hovered()
            {
                pointed = Some(MarkerKey::of(marker));
            }
            if row.clicked()
            {
                action = Some(MapAction::GoTo(*index));
            }
        }
    });
    fade_ends(ui, &drawn);
    panel.pointed = pointed.or(panel.pointed.take());
    return action;
}

/// The places of the shown markers in the model's list, in the order of the list.
fn listed_markers(panel: &MapPanelState, map: &ShownMap) -> Vec<usize>
{
    let search = panel.search.trim();
    let words = (!search.is_empty()).then(|| return SearchWords::new(search));
    let shown = map.model.markers.iter().enumerate().filter(|(_, marker)| return panel.shows_with(map, marker, words.as_ref()));
    let mut listed: Vec<usize> = shown.map(|(index, _)| return index).collect();
    if panel.nearest_first
    {
        sort_by_distance(map, &mut listed);
    }
    return listed;
}

/// Order markers, named by their number in the model, from where the player
/// saved outwards.
pub(super) fn sort_by_distance(map: &ShownMap, listed: &mut [usize])
{
    listed.sort_by_cached_key(|index| {
        let distance = map.model.markers.get(*index).and_then(|marker| return map.distance(marker));
        // A marker without a place comes last.
        return (OrderedDistance(distance.unwrap_or(f64::MAX)), *index);
    });
}

#[derive(Clone, Copy)]
pub(super) struct RowLook<'a>
{
    pub(super) is_selected: bool,
    /// The user hid it, and it is still there.
    pub(super) is_faded: bool,
    /// The pointer is on it on the map.
    pub(super) is_lit: bool,
    /// The list tells what was done, so that is no less important than the rest.
    pub(super) is_news: bool,
    /// What the list is about, in few words at the end of the row: how far away it is, or
    /// how much more of it there is.
    pub(super) end: Option<(&'a str, Color32)>,
    /// Who of the characters the distance counts from, when it is not the one that is played.
    pub(super) near: Option<&'a str>,
    /// What was searched for: it stands out in the name and below it.
    pub(super) search: &'a str,
}

pub(super) fn marker_row(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, look: RowLook<'_>) -> egui::Response
{
    let RowLook { is_selected, is_faded, is_lit, is_news, end, near, search } = look;
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_selected, &marker.item_name);
    });
    let colors = colors(ui);
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    if is_selected
    {
        ui.painter().rect(row, corner, colors.chosen, egui::Stroke::new(1.0_f32, colors.accent), egui::StrokeKind::Inside);
    }
    else if is_lit
    {
        light_row(ui, row);
    }
    else if response.hovered() || response.has_focus()
    {
        ui.painter().rect_filled(row, corner, colors.hovered);
    }
    let standing = Standing::of(marker);
    let badge = pos2(row.left() + BADGE_COLUMN, row.center().y);
    let is_told_done = is_news && standing == Standing::Done;
    // A column of ticks would not say what was done: there each keeps the sign it had on the map.
    let sign = if is_told_done { Standing::Open } else { standing };
    look_of_marker(map, marker).paint_marker(ui.painter(), badge, BADGE, sign);
    if is_told_done
    {
        let at = pos2(badge.x + BADGE * 0.8, badge.y + BADGE * 0.8);
        ui.painter().circle_filled(at, TICK + 1.5, colors.surface);
        ui.painter().circle_filled(at, TICK, state_color(MarkerState::Done));
        Icon::Check.paint(ui.painter(), at, TICK * 1.6, Color32::WHITE);
    }

    let left = row.left() + TEXT_COLUMN;
    let mut right = row.right() - 10.0;
    if let Some((words, ink)) = end
    {
        let figure = ui.painter().layout_no_wrap(words.to_string(), theme::strong_font(ui.style(), theme::SMALL_SIZE), ink);
        right -= figure.size().x;
        ui.painter().galley(pos2(right, row.center().y - figure.size().y / 2.0), figure, ink);
        right -= 10.0;
    }
    let color = marker.standing.as_ref().and_then(|standing| return availability_color(&standing.availability));
    let hint = marker.standing.as_ref().and_then(ItemStanding::hint);
    let has_clock = ending_ring(marker).is_some() && hint.is_none();
    if has_clock
    {
        Icon::Clock.paint(ui.painter(), pos2(right - 7.0, row.center().y), 15.0, color.unwrap_or(colors.warning));
        right -= 22.0;
    }
    else if marker.world.is_none()
    {
        let quiet = shortened_line(ui, "not on the map", 100.0, colors.faint);
        right -= quiet.size().x;
        ui.painter().galley(pos2(right, row.center().y - quiet.size().y / 2.0), quiet, colors.faint);
        right -= 8.0;
    }
    if is_faded
    {
        Icon::EyeOff.paint(ui.painter(), pos2(right - 7.0, row.center().y), 15.0, colors.faint);
        right -= 22.0;
    }
    let ink = if is_faded { colors.faint } else if standing == Standing::Done && !is_news { colors.muted } else { colors.text };
    let name = shortened_found(ui, &marker.item_name, search, right - left, ink);
    ui.painter().galley(pos2(left, row.top() + 4.0), name, ink);
    let near = near.map(|name| return format!("Near {name}"));
    let told = [marker.giver(), marker.area.as_deref(), Some(map.category_name(&marker.category))];
    let names: Vec<&str> = told.iter().flatten().copied().chain([marker.item_name.as_str()]).collect();
    let fact = map.model.fact_with(marker, &SearchWords::new(search).left_by(&names)).map(|fact| return from_what_was_found(fact, search));
    let words = [fact.as_deref(), near.as_deref()].into_iter().chain(told);
    let place: Vec<&str> = words.flatten().collect();
    let below = row.center().y + 2.0;
    // What the name has says already why the marker is listed.
    let below_the_name = if is_found_in(search, &marker.item_name) { "" } else { search };
    let mut start = left;
    if let Some(hint) = hint
    {
        // What presses, or what is short, comes before where it is.
        let ink = color.map_or(colors.muted, |mark| return theme::ink(ui, mark));
        let hint = shortened_small(ui, &hint, right - left, ink);
        start += hint.size().x + HINT_GAP;
        ui.painter().galley(pos2(left, below), hint, ink);
    }
    if right - start > LEAST_PLACE
    {
        ui.painter().galley(pos2(start, below), whole_words_found(ui, &place, below_the_name, right - start, colors.faint), colors.faint);
    }
    hint_beside(&response, Some((map, marker, None)), |ui| row_hint(ui, map, marker, (has_clock, is_faded)));
    return response;
}

/// What the row is about, and not all of its place: that comes in a line of its own. Then
/// what the signs at its end stand for, and what a click does.
fn row_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, (has_clock, is_faded): (bool, bool))
{
    item_facts(ui, map, marker);
    if let Some(others) = left_beside(map, marker)
    {
        ui.label(theme::muted(ui, others));
    }
    if let Some(distance) = way_to(map, marker)
    {
        let whom = map.other_near(marker).unwrap_or(map.from_where());
        ui.label(theme::muted(ui, format!("{distance} away from {whom}")));
    }
    let signs = [
        (has_clock, "The clock: its time in the story ends, so do it before that."),
        (is_faded, "The crossed eye: you hid its mark."),
        (marker.world.is_none(), "The game's files give no place for it, so it stands only in this list."),
    ];
    for (_, words) in signs.into_iter().filter(|(is_there, _)| return *is_there)
    {
        ui.label(theme::muted(ui, words));
    }
    click_line(ui, OPENS_CARD);
}

/// What else is left at the place of an item: `2 more left here`.
fn left_beside(map: &ShownMap, marker: &MapMarker) -> Option<String>
{
    let place = Place::of(map, marker);
    let others = place.items.iter().filter(|(_, item)| return !std::ptr::eq(*item, marker) && item.state == MarkerState::Missing).count();
    let more = if marker.state == MarkerState::Missing { " more" } else { "" };
    return (others > 0).then(|| return format!("{others}{more} left here"));
}

/// A distance that lists can be sorted by.
#[derive(PartialEq)]
struct OrderedDistance(f64);

impl Eq for OrderedDistance {}

impl PartialOrd for OrderedDistance
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering>
    {
        return Some(self.cmp(other));
    }
}

impl Ord for OrderedDistance
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering
    {
        return self.0.total_cmp(&other.0);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use crate::capabilities::world_map::PlayerPlace;

    #[test]
    fn a_row_tells_how_much_more_is_left_at_its_place()
    {
        let mut map = sample_map();
        let first = map.model.markers.first().expect("a marker").clone();
        let at_one_place = [MarkerState::Done, MarkerState::Missing, MarkerState::Missing].map(|state| {
            let mut marker = first.clone();
            marker.state = state;
            return marker;
        });
        map.model.markers = at_one_place.to_vec();
        let told = |index: usize| return left_beside(&map, map.model.markers.get(index).expect("a marker"));
        assert_eq!(told(0).as_deref(), Some("2 left here"));
        assert_eq!(told(1).as_deref(), Some("1 more left here"));
        map.model.markers.truncate(1);
        assert_eq!(left_beside(&map, map.model.markers.first().expect("a marker")), None);
    }

    #[test]
    fn the_nearest_marker_comes_first_and_one_without_a_place_last()
    {
        let mut map = sample_map();
        map.model.players.push(PlayerPlace { name: None, world: [-40.0, -40.0], area: None, is_start: false, is_home: false, is_played: true, is_live: false });
        let mut panel = MapPanelState::default();
        assert_eq!(listed_markers(&panel, &map), [0, 1, 2, 3]);
        panel.nearest_first = true;
        assert_eq!(listed_markers(&panel, &map), [2, 0, 1, 3]);
    }
}
