//! The card of the selected marker, over the top right corner of the map.

use std::path::Path;
use eframe::egui::{self, Color32, pos2};
use super::MapAction;
use super::closed_areas::closed_strip;
use super::floating_windows::MARKER_CARD;
use super::hover_card::closed_unsaid;
use super::markers::look_of_marker;
use super::place::Place;
use super::useful_spots::{count_in_words, serving};
use super::what_follows::following;
use super::super::cards::floating_frame;
use super::super::chips::{badge, choice};
use super::super::compact_text::{distance_in_words, why_unknown};
use super::super::fact_table::{explained_row, explained_table, explained_value, risk_row, row_of_tiles};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints::marker_card as hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::progress_marks::{progress_bar, share_of};
use super::super::scroll_fade::show_faded_in_card;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{HowHigh, MapPanelState, MapRoute, MarkerKey, ShownMap};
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
    /// How it lies among what stands around it, while the 3D world is there to tell.
    pub(super) how_high: Option<HowHigh>,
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
    let right = super::view_controls::right_of_cards(canvas);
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
pub(super) fn card_head<'a>(ui: &mut egui::Ui, tile: impl FnOnce(&mut egui::Ui), name: impl Into<Said<'a>>, below: impl Into<Said<'a>>) -> bool
{
    let (name, below) = (name.into(), below.into());
    let mut is_closed = false;
    ui.horizontal_top(|ui| {
        tile(ui);
        let width = ui.available_width() - super::super::icons::ICON_BUTTON_SIDE - ui.spacing().item_spacing.x;
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(theme::strong(ui, name.name(), theme::SUBTITLE_SIZE)).wrap()).titled(name);
            ui.add(egui::Label::new(theme::muted(ui, below.name())).wrap()).titled(below);
        });
        is_closed = icon_button(ui, Icon::Close, &hints::CLOSE_CARD).clicked();
    });
    return is_closed;
}

/// Where to look for something, up or down.
fn how_high_in_words(how_high: HowHigh, is_in_metres: bool) -> String
{
    const ABOVE: &str = "above the ground around it";
    let (words, measured) = match how_high
    {
        HowHigh::UnderWater(deep) => ("Under water", Some((deep, "deep"))),
        HowHigh::Below => ("Below the surface", None),
        HowHigh::Up(up) => ("Up high", Some((up, ABOVE))),
        HowHigh::Covered(up) => ("Under a roof or a bridge", up.map(|up| return (up, ABOVE))),
    };
    let measured = measured.filter(|_| return is_in_metres);
    return measured.map_or_else(|| return words.to_string(), |(metres, from)| return format!("{words}, {metres:.0} m {from}"));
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
    explained_row(ui, &hints::OTHER_STARTS, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for other in marker.others.iter().take(STARTS_NAMED)
            {
                let [x, y] = other.world;
                let name = other.area.clone().unwrap_or_else(|| return format!("{x:.0}, {y:.0}"));
                if ui.link(name).explained(&hints::BEGIN_THERE).clicked()
                {
                    action = Some(MapAction::BeginAt { place: other.world, marker: MarkerKey::of(marker), goes_there: true });
                }
            }
            if let Some(more) = marker.others.len().checked_sub(STARTS_NAMED).filter(|more| return *more > 0)
            {
                ui.label(theme::muted(ui, format!("and {more} more"))).explained(&hints::OTHER_STARTS);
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
    let CardFacts { wanted, refused, by_hand, note, edition, is_alone, on_route, near, how_high, .. } = *card;
    let mut action = None;
    let whole = Place::of(map, marker);
    let beside = whole.items.len().saturating_sub(1);
    let place = if is_alone { Place::alone(map, marker) } else { whole };
    let look = look_of_marker(map, marker);
    let category = map.category_name(&marker.category);
    let tile = |ui: &mut egui::Ui| {
        look.tile(ui, TILE_SIDE).explained(hints::KIND.named(category));
    };
    if card_head(ui, tile, hints::ITEM.named(place.name(marker)), hints::KIND.named(category))
    {
        action = Some(MapAction::Deselect);
    }
    ui.add_space(4.0);
    if place.is_shared()
    {
        ui.horizontal(|ui| {
            let words = ui.label(theme::muted(ui, place.summary()));
            let width = ui.available_width();
            let bar = progress_bar(ui, width, share_of(place.count(MarkerState::Done), place.items.len()));
            words.union(bar).explained(&hints::PLACE_SUMMARY);
        });
        action = place_items(ui, map, &place, marker, canvas.height() * ITEMS_SHARE).or(action.take());
        ui.separator();
        // The card has the name already where all of the place shares it.
        let own = if marker.item_name == place.name(marker) { category } else { marker.item_name.as_str() };
        let name = egui::Label::new(theme::strong(ui, own, theme::BODY_SIZE)).wrap();
        ui.add(name).explained(hints::SELECTED.named(&marker.item_name));
    }
    else if beside > 0 && ui.link(format!("and {beside} more at this place")).explained(&hints::MORE_HERE).clicked()
    {
        action = place.items.first().map(|(index, _)| return MapAction::Select(*index));
    }
    ui.horizontal(|ui| {
        standing_badge(ui, marker).explained(standing_hint(marker));
        if let Some(person) = marker.giver()
        {
            let from = ui.label(theme::muted(ui, "from"));
            from.union(ui.label(theme::strong(ui, person, theme::BODY_SIZE))).explained(hints::GIVER.named(person));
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
        if let Some(name) = explained_table(ui, standing, known)
        {
            action = Some(MapAction::GoToName(name));
        }
    }
    action = following(ui, map, marker).or(action.take());
    let quiet = colors(ui).muted;
    if let Some(worth) = map.model.gains.of_item(&marker.category, &marker.item_id)
    {
        let ink = colors(ui).text;
        explained_value(ui, &hints::WORTH, &worth.of_one_in_words(), ink);
    }
    match (marker.world, &marker.area)
    {
        (Some([x, y]), Some(area)) => explained_row(ui, &hints::DISTRICT, |ui| {
            let now = format!("The place itself is at {x:.0}, {y:.0}");
            if ui.link(area).explained(hints::DISTRICT_LINK.now(now)).clicked()
            {
                action = Some(MapAction::Outline(area.clone()));
            }
        }),
        (Some([x, y]), None) => match &marker.beside
        {
            Some(beside) => explained_row(ui, &hints::DISTRICT, |ui| {
                let now = format!("The place itself is at {x:.0}, {y:.0}, outside every district");
                if ui.link(format!("near {beside}")).explained(hints::DISTRICT_LINK.now(now)).clicked()
                {
                    action = Some(MapAction::Outline(beside.clone()));
                }
            }),
            None => explained_value(ui, &hints::POSITION, &format!("{x:.0}, {y:.0}"), quiet),
        },
        (None, _) => explained_value(ui, &hints::POSITION, "The game's files give none.", quiet),
    }
    if let Some(how_high) = how_high
    {
        let ink = colors(ui).text;
        explained_value(ui, &hints::HOW_HIGH, &how_high_in_words(how_high, map.model.layout.routes.is_in_metres), ink);
    }
    action = other_starts(ui, marker).or(action.take());
    if let Some((start, end)) = marker.world.zip(marker.end)
    {
        let length = distance_in_words(distance(start, end), map.model.layout.routes.is_in_metres);
        let length = length.map(|length| return format!("{length} from there, ")).unwrap_or_default();
        let [x, y] = end;
        let place = map.model.district_at(end).map_or_else(|| return format!("at {x:.0}, {y:.0}"), |name| return format!("in {name}"));
        explained_value(ui, &hints::ENDS, &format!("{length}{place}"), quiet);
    }
    for (kind, useful) in serving(map, marker)
    {
        explained_row(ui, hints::USEFUL_PLACES.named(&useful.spec.name), |ui| {
            if ui.link(count_in_words(useful, marker)).explained(&hints::USEFUL_PLACES_LINK).clicked()
            {
                action = Some(MapAction::ShowServing(kind));
            }
        });
    }
    if !marker.characters.is_empty()
    {
        let ink = colors(ui).text;
        explained_value(ui, &hints::PLAYABLE_BY, &marker.characters.join(", "), ink);
    }
    if !near.is_empty()
    {
        ui.add_space(2.0);
        row_of_tiles(ui, &hints::NEARBY, nearby::TILE_SIDE, |ui| action = near_tiles(ui, map, near).or(action.take()));
    }
    // What is told ends here, and what can be done with it begins.
    ui.add_space(6.0);
    action = tools(ui, map, marker, &place, card).or(action.take());
    // A mark counts only where the save knows items one by one.
    if let Some(reason) = map.count_only_reason(&marker.category)
    {
        ui.weak(why_unknown(reason)).explained(&hints::COUNT_ONLY);
    }
    else if marker.state == MarkerState::Unknown || by_hand.is_some()
    {
        ui.weak("The save does not record this item. You can mark it yourself:").explained(&hints::OWN_MARK);
        ui.horizontal(|ui| {
            let mut marked = by_hand;
            for (done, text, hint) in [
                (None, "Not known", &hints::NOT_KNOWN),
                (Some(true), "Done", &hints::OWN_DONE),
                (Some(false), "Missing", &hints::OWN_MISSING),
            ]
            {
                choice(ui, &mut marked, done, text, None).explained(hint.named(text));
            }
            if marked != by_hand
            {
                action = Some(MapAction::MarkSelected(marked));
            }
        });
    }
    else if !is_marked_beside(map, marker, card)
        && let Some(clicked) = mark_in_save(ui, map, marker, (wanted, refused))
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
pub(super) fn standing_badge(ui: &mut egui::Ui, marker: &MapMarker) -> egui::Response
{
    let ink = standing_ink(ui, marker);
    return badge(ui, &standing_words(marker), ink);
}

/// What the word on that chip means.
fn standing_hint(marker: &MapMarker) -> &'static Hint
{
    return if is_known_to_be_open(marker) { &hints::CAN_BE_DONE } else { Standing::of(marker).hint() };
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
    if labeled_button(ui, Icon::ChevronDown, "More", Weight::Plain).explained(hints::MORE_FACTS.named("More")).clicked()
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

/// Whether the way there is offered: not to the next stop of a route, where it is shown.
fn is_way_offered(map: &ShownMap, marker: &MapMarker, card: &CardFacts<'_>) -> bool
{
    return card.on_route != OnRoute::Next && can_be_gone_to(map, marker);
}

/// Whether the button that marks the item stands at the begin of the line of tools, where
/// the way there would be.
fn is_marked_beside(map: &ShownMap, marker: &MapMarker, card: &CardFacts<'_>) -> bool
{
    let is_known = marker.state != MarkerState::Unknown && card.by_hand.is_none() && map.count_only_reason(&marker.category).is_none();
    // "Mark not done in the save" has no room beside the tools of a world.
    let is_too_long = map.has_world() && marker.state == MarkerState::Done;
    return is_known && card.wanted.is_none() && !is_too_long && !is_way_offered(map, marker, card);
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
            badge(ui, text, color).explained(hints::WAITING_MARK.named(text));
            is_taken_back = ui.button("Take it back").explained(&hints::TAKE_BACK).clicked();
        });
        return is_taken_back.then_some(MapAction::WantSelected(!done));
    }
    let done = marker.state != MarkerState::Done;
    let button = if done
    {
        labeled_button(ui, Icon::Check, "Mark done in the save", Weight::Plain).explained(&hints::MARK_DONE)
    }
    else
    {
        labeled_button(ui, Icon::Close, "Mark not done in the save", Weight::Plain).explained(&hints::MARK_NOT_DONE)
    };
    return button.clicked().then_some(MapAction::WantSelected(done));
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
mod place_items;
mod tools;
pub(super) use self::nearby::{Near, near_to};
use self::nearby::near_tiles;
use self::place_items::place_items;
use self::tools::{note_field, tools};

#[cfg(test)]
mod tests;
