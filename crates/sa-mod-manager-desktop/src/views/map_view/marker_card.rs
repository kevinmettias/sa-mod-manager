//! The card of the selected marker, over the top right corner of the map.

use std::path::Path;
use eframe::egui::{self, Color32, CornerRadius, pos2, vec2};
use super::MapAction;
use super::category_list::shortened_line;
use super::closed_areas::closed_strip;
use super::floating_windows::MARKER_CARD;
use super::hover_card::{closed_unsaid, own_part};
use super::markers::look_of_marker;
use super::place::Place;
use super::useful_spots::{count_in_words, serving};
use super::super::cards::floating_frame;
use super::super::chips::{badge, choice};
use super::super::compact_text::distance_in_words;
use super::super::fact_table::{fact_table, risk_row, row, row_of_tiles, value};
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::progress_marks::{progress_bar, share_of};
use super::super::scroll_fade::show_faded_in_card;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MapRoute, MarkerKey, ShownMap};
use crate::capabilities::world_map::{MapMarker, MarkerState};
use crate::capabilities::world_map::pins::Hiding;
use crate::capabilities::world_map::route::distance;

pub(super) const CARD_WIDTH: f32 = 340.0;
pub(super) const CARD_MARGIN: f32 = 12.0;

/// What the frame of a card takes of its height.
const FRAME_ROOM: f32 = 40.0;

/// In a very low window the card scrolls and does not vanish.
const LEAST_HEIGHT: f32 = 160.0;
/// The part of the map's height the items of one place may take before they scroll.
const ITEMS_SHARE: f32 = 0.4;

const TILE_SIDE: f32 = 36.0;
const ITEM_ROW: f32 = 28.0;

/// With less of the map than this beside it, the card of a stop opens folded: the
/// way to the stop is what a route is about.
const WAY_ROOM: f32 = 300.0;

/// What an item has to do with the route that is planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OnRoute
{
    /// There is no route, or none that goes on.
    NoRoute,
    /// The route goes on somewhere else.
    Elsewhere,
    /// The way leads there now.
    Next,
}

impl OnRoute
{
    pub(super) fn of(panel: &MapPanelState, marker: &MapMarker) -> Self
    {
        return match panel.route.as_ref().and_then(MapRoute::next_stop)
        {
            None => Self::NoRoute,
            Some(stop) if stop.missing.iter().any(|key| return key.is(marker)) => Self::Next,
            Some(_) => Self::Elsewhere,
        };
    }
}

/// What the card needs beside the map.
pub(super) struct CardFacts<'a>
{
    pub(super) game_root: &'a Path,
    /// What the user asked the item to be in the save, not written yet.
    pub(super) wanted: Option<bool>,
    /// Why nothing can be marked in the save now.
    pub(super) refused: Option<&'static str>,
    /// What the user said of an item the save does not record.
    pub(super) by_hand: Option<bool>,
    /// The user's note on the item; empty without one.
    pub(super) note: &'a str,
    /// Keeps the note of one item out of the undo of another.
    pub(super) edition: u32,
    /// How the user hid the item.
    pub(super) hiding: Option<Hiding>,
    /// It is about this item alone, not about all at its place.
    pub(super) is_alone: bool,
    pub(super) on_route: OnRoute,
    /// What else can be done around there.
    pub(super) near: &'a [Near],
}

pub(super) fn marker_card(
    ui: &egui::Ui,
    canvas: egui::Rect,
    map: &ShownMap,
    marker: &MapMarker,
    card: &CardFacts<'_>,
) -> Option<MapAction>
{
    // The buttons over the map keep the edge of it, so the card stands beside them.
    let right = canvas.right() - 2.0 * CARD_MARGIN - super::view_controls::PLATE_SIDE;
    let corner = pos2(right, canvas.top() + CARD_MARGIN);
    let height = (canvas.height() - 2.0 * CARD_MARGIN - FRAME_ROOM).max(LEAST_HEIGHT);
    let area = egui::Area::new(egui::Id::new(MARKER_CARD)).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner);
    let shown = area.show(ui.ctx(), |ui| {
        let frame = floating_frame(ui).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            // Else the card keeps the height of the first one that was opened.
            ui.set_max_height(height);
            let rows = egui::ScrollArea::vertical().id_salt("map_card_rows").max_height(height);
            return show_faded_in_card(ui, rows, |ui| return card_rows(ui, canvas, map, marker, card)).inner;
        });
        return frame.inner;
    });
    return shown.inner;
}

/// The top of a card: the tile of the category, the name with a line under it,
/// and the button that closes the card. Returns whether that was clicked.
pub(super) fn card_head(ui: &mut egui::Ui, tile: impl FnOnce(&mut egui::Ui), name: &str, below: &str) -> bool
{
    let mut is_closed = false;
    ui.horizontal_top(|ui| {
        tile(ui);
        let width = ui.available_width() - super::super::icons::ICON_BUTTON_SIDE - ui.spacing().item_spacing.x;
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(theme::strong(ui, name, theme::SUBTITLE_SIZE)).wrap());
            ui.add(egui::Label::new(theme::muted(ui, below)).wrap());
        });
        is_closed = icon_button(ui, Icon::Close, "Close (Escape)").clicked();
    });
    return is_closed;
}

/// So many of the other places are named, the nearest first.
const STARTS_NAMED: usize = 4;

/// The other places where it can be begun just as well, each to go to.
fn other_starts(ui: &mut egui::Ui, marker: &MapMarker) -> Option<MapAction>
{
    if marker.others.is_empty()
    {
        return None;
    }
    let mut action = None;
    row(ui, "Or at", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for other in marker.others.iter().take(STARTS_NAMED)
            {
                let [x, y] = other.world;
                let name = other.area.clone().unwrap_or_else(|| return format!("{x:.0}, {y:.0}"));
                if ui.link(name).on_hover_text("Begin there instead, and go to that place").clicked()
                {
                    action = Some(MapAction::BeginAt { place: other.world, marker: MarkerKey::of(marker), goes_there: true });
                }
            }
            if let Some(more) = marker.others.len().checked_sub(STARTS_NAMED).filter(|more| return *more > 0)
            {
                ui.label(theme::muted(ui, format!("and {more} more")));
            }
        });
    });
    return action;
}

fn card_rows(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    map: &ShownMap,
    marker: &MapMarker,
    card: &CardFacts<'_>,
) -> Option<MapAction>
{
    let CardFacts { wanted, refused, by_hand, note, edition, is_alone, on_route, near, .. } = *card;
    let mut action = None;
    let whole = Place::of(map, marker);
    let beside = whole.items.len().saturating_sub(1);
    let place = if is_alone { Place::alone(map, marker) } else { whole };
    let look = look_of_marker(map, marker);
    let tile = |ui: &mut egui::Ui| {
        look.tile(ui, TILE_SIDE);
    };
    if card_head(ui, tile, place.name(marker), map.category_name(&marker.category))
    {
        action = Some(MapAction::Deselect);
    }
    ui.add_space(4.0);
    if place.is_shared()
    {
        ui.horizontal(|ui| {
            ui.label(theme::muted(ui, place.summary()));
            let width = ui.available_width();
            progress_bar(ui, width, share_of(place.count(MarkerState::Done), place.items.len()));
        });
        action = place_items(ui, map, &place, marker, canvas.height() * ITEMS_SHARE).or(action.take());
        ui.separator();
        ui.add(egui::Label::new(theme::strong(ui, marker.item_name.as_str(), theme::BODY_SIZE)).wrap());
    }
    else if beside > 0 && ui.link(format!("and {beside} more at this place")).on_hover_text("Show all of them in this card").clicked()
    {
        action = place.items.first().map(|(index, _)| return MapAction::Select(*index));
    }
    ui.horizontal(|ui| {
        standing_badge(ui, marker);
        if let Some(person) = marker.giver()
        {
            ui.label(theme::muted(ui, "from"));
            ui.label(theme::strong(ui, person, theme::BODY_SIZE));
        }
    });
    if let Some(area) = closed_unsaid(map, marker)
    {
        closed_strip(ui, area);
    }
    let beside_card = canvas.width() - CARD_WIDTH - FRAME_ROOM - 2.0 * CARD_MARGIN - super::view_controls::PLATE_SIDE;
    if on_route == OnRoute::Next && beside_card < WAY_ROOM && !unfolded(ui, marker)
    {
        return action;
    }
    ui.add_space(2.0);
    if let Some(standing) = &marker.standing
    {
        let known = |name: &str| return map.model.markers.iter().filter(|marker| return marker.item_name == name).count() == 1;
        if let Some(name) = fact_table(ui, standing, known)
        {
            action = Some(MapAction::GoToName(name));
        }
    }
    let quiet = colors(ui).muted;
    if let Some(worth) = map.model.gains.of_item(&marker.category, &marker.item_id)
    {
        row(ui, "Worth", |ui| value(ui, &worth.of_one_in_words(), colors(ui).text));
    }
    match (marker.world, &marker.area)
    {
        (Some([x, y]), Some(area)) => row(ui, "District", |ui| {
            if ui.link(area).on_hover_text(format!("Show its boundary on the map. The place is at {x:.0}, {y:.0}")).clicked()
            {
                action = Some(MapAction::Outline(area.clone()));
            }
        }),
        (Some([x, y]), None) => row(ui, "Position", |ui| value(ui, &format!("{x:.0}, {y:.0}"), quiet)),
        (None, _) => row(ui, "Position", |ui| value(ui, "The game's files give none.", quiet)),
    }
    action = other_starts(ui, marker).or(action.take());
    if let Some((start, end)) = marker.world.zip(marker.end)
    {
        let length = distance_in_words(distance(start, end), map.model.layout.routes.is_in_metres);
        let length = length.map(|length| return format!("{length} from there, ")).unwrap_or_default();
        let [x, y] = end;
        let place = map.model.district_at(end).map_or_else(|| return format!("at {x:.0}, {y:.0}"), |name| return format!("in {name}"));
        row(ui, "Ends", |ui| value(ui, &format!("{length}{place}"), quiet));
    }
    for (_, useful) in serving(map, marker)
    {
        row(ui, &useful.spec.name, |ui| value(ui, &count_in_words(useful), quiet));
    }
    if !marker.characters.is_empty()
    {
        row(ui, "Playable by", |ui| value(ui, &marker.characters.join(", "), colors(ui).text));
    }
    if !near.is_empty()
    {
        ui.add_space(2.0);
        row_of_tiles(ui, "Nearby", nearby::TILE_SIDE, |ui| action = near_tiles(ui, map, near).or(action.take()));
    }
    // What is told ends here, and what can be done with it begins.
    ui.add_space(6.0);
    action = tools(ui, map, marker, &place, card).or(action.take());
    // A mark counts only where the save knows items one by one.
    if let Some(reason) = map.count_only_reason(&marker.category)
    {
        ui.weak(format!("Not known one by one: {reason}."));
    }
    else if marker.state == MarkerState::Unknown || by_hand.is_some()
    {
        ui.weak("The save does not record this item. You can mark it yourself:");
        ui.horizontal(|ui| {
            let mut marked = by_hand;
            for (done, text) in [(None, "Not known"), (Some(true), "Done"), (Some(false), "Missing")]
            {
                choice(ui, &mut marked, done, text, None);
            }
            if marked != by_hand
            {
                action = Some(MapAction::MarkSelected(marked));
            }
        });
    }
    else if let Some(clicked) = mark_in_save(ui, map, marker, (wanted, refused))
    {
        action = Some(clicked);
    }
    if let Some(written) = note_field(ui, marker, note, edition)
    {
        action = Some(MapAction::NoteSelected(written));
    }
    return action;
}

/// The chip that says how an item stands.
pub(super) fn standing_badge(ui: &mut egui::Ui, marker: &MapMarker)
{
    badge(ui, &standing_words(marker), standing_ink(ui, marker));
}

fn standing_words(marker: &MapMarker) -> String
{
    if !is_known_to_be_open(marker)
    {
        return Standing::of(marker).word().to_string();
    }
    let hour = marker.standing.as_ref().and_then(|standing| return standing.closed_until());
    return hour.map_or_else(|| return "can be done now".to_string(), |hour| return format!("can be done from {hour}"));
}

/// The colour of that chip. What can be done now has the accent, as its count in the
/// list has: orange is the ground that is closed.
pub(super) fn standing_ink(ui: &egui::Ui, marker: &MapMarker) -> Color32
{
    return if is_known_to_be_open(marker) { colors(ui).accent } else { Standing::of(marker).color() };
}

/// Not every game tells when something can be done.
fn is_known_to_be_open(marker: &MapMarker) -> bool
{
    return marker.standing.is_some() && Standing::of(marker) == Standing::Open;
}

/// Whether there is a way to it, and something to do at the end of it.
fn can_be_gone_to(map: &ShownMap, marker: &MapMarker) -> bool
{
    let has_way = marker.world.is_some() && map.can_place_markers() && !map.model.players.is_empty();
    return has_way && marker.is_open() && marker.can_be_done_now();
}

/// The foot of a folded card: what to be careful of there, and the button that shows
/// the rest. Returns whether the card is open as a whole.
fn unfolded(ui: &mut egui::Ui, marker: &MapMarker) -> bool
{
    let id = egui::Id::new(("map_card_unfolded", &marker.category, &marker.item_id));
    if ui.data(|data| return data.get_temp::<bool>(id)).unwrap_or(false)
    {
        return true;
    }
    if let Some(standing) = &marker.standing
    {
        risk_row(ui, standing);
    }
    if labeled_button(ui, Icon::ChevronDown, "More", Weight::Plain).on_hover_text("When, where and with what it can be done").clicked()
    {
        ui.data_mut(|data| data.insert_temp(id, true));
    }
    return false;
}

/// Why the item cannot be marked in the save, if it cannot.
fn refusal<'r>(map: &'r ShownMap, marker: &MapMarker, refused: Option<&'static str>) -> Option<&'r str>
{
    let unmarkable = map.model.unmarkable.get(&(marker.category.clone(), marker.item_id.clone()));
    return unmarkable.map(String::as_str).or(refused);
}

/// The button that marks the item in the save, where that can be done.
fn mark_in_save(
    ui: &mut egui::Ui,
    map: &ShownMap,
    marker: &MapMarker,
    (wanted, refused): (Option<bool>, Option<&'static str>),
) -> Option<MapAction>
{
    if refusal(map, marker, refused).is_some()
    {
        return None;
    }
    if let Some(done) = wanted
    {
        let text = if done { "To be marked done in the save" } else { "To be marked not done in the save" };
        let color = colors(ui).accent;
        let mut is_taken_back = false;
        ui.horizontal_wrapped(|ui| {
            badge(ui, text, color);
            is_taken_back = ui.button("Take it back").clicked();
        });
        return is_taken_back.then_some(MapAction::WantSelected(!done));
    }
    let done = marker.state != MarkerState::Done;
    let button = if done
    {
        labeled_button(ui, Icon::Check, "Mark done in the save", Weight::Plain)
    }
    else
    {
        labeled_button(ui, Icon::Close, "Mark not done in the save", Weight::Plain)
    };
    return button.clicked().then_some(MapAction::WantSelected(done));
}

/// Everything at the place of the selected item; clicking one selects it. The list
/// opens where the selected one is, below those that are done.
fn place_items(
    ui: &mut egui::Ui,
    map: &ShownMap,
    place: &Place<'_>,
    selected: &MapMarker,
    height: f32,
) -> Option<MapAction>
{
    let mut action = None;
    let name = place.name(selected);
    let is_of_one_category = place.is_of_one_category();
    let mut headed: Option<&str> = None;
    let shown_last = ui.id().with("map_place_items_shown");
    let key = MarkerKey::of(selected);
    let is_new = !ui.is_sizing_pass() && ui.data(|data| return data.get_temp::<MarkerKey>(shown_last)).as_ref() != Some(&key);
    show_faded_in_card(ui, egui::ScrollArea::vertical().id_salt("map_place_items").max_height(height), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for (index, item) in &place.items
        {
            if !is_of_one_category && headed != Some(item.category.as_str())
            {
                headed = Some(&item.category);
                ui.add_space(3.0);
                ui.label(egui::RichText::new(map.category_name(&item.category)).size(theme::TINY_SIZE).color(colors(ui).faint));
            }
            let is_selected = std::ptr::eq(*item, selected);
            let row = item_row(ui, map, item, own_part(&item.item_name, name), is_selected);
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
    });
    if is_new
    {
        ui.data_mut(|data| return data.insert_temp(shown_last, key));
    }
    return action;
}

fn item_row(ui: &mut egui::Ui, map: &ShownMap, item: &MapMarker, text: &str, is_selected: bool) -> egui::Response
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_ROW), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_selected, text));
    let colors = colors(ui);
    if is_selected || response.hovered() || response.has_focus()
    {
        let fill = if is_selected { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let middle = row.center().y;
    look_of_marker(map, item).paint_marker(ui.painter(), pos2(row.left() + 15.0, middle), 8.0, Standing::of(item));
    let ink = if item.state == MarkerState::Done { colors.muted } else { colors.text };
    let galley = shortened_line(ui, text, row.width() - 40.0, ink);
    ui.painter().galley(pos2(row.left() + 32.0, middle - galley.size().y / 2.0), galley, ink);
    return response;
}

/// The command that opens this marker again: in this game, and in this save
/// when the user picked it.
fn marker_command(game_root: &Path, map: &ShownMap, marker: &MapMarker) -> String
{
    let save = if map.save.is_picked { format!(" {}", quoted(&map.save.path.display().to_string())) } else { String::new() };
    return format!(
        "sa-mod-manager map{save} --install {} --marker {} --open",
        quoted(&game_root.display().to_string()),
        quoted(&format!("{}:{}:{}", marker.package, marker.category, marker.item_id)),
    );
}

/// One argument as PowerShell and Bash read it back unchanged. Between single
/// quotes both leave everything alone, `$` too; they differ only on how a
/// single quote itself is written there, so text with one is put between
/// double quotes. When that text also has a `$` or a backtick, PowerShell's way
/// is used.
fn quoted(text: &str) -> String
{
    if !text.contains('\'')
    {
        return format!("'{text}'");
    }
    if text.contains(['$', '`', '"'])
    {
        return format!("'{}'", text.replace('\'', "''"));
    }
    return format!("\"{text}\"");
}

mod nearby;
mod tools;
pub(super) use self::nearby::{Near, near_to};
use self::nearby::near_tiles;
use self::tools::{note_field, tools};

#[cfg(test)]
mod tests;
