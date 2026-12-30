//! How large the places of the map are: all land, what is picked beside the rest, and each
//! city and county to pick from. It takes the place of the list beside the map, and lies over
//! the upper left corner of a map that has the whole width.

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use super::MapAction;
use super::changes_card::{SIGN_SIDE, over_corner};
use super::super::chips::choice;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::progress_marks::paint_bar;
use super::super::scroll_fade::show_faded_in_card;
use super::super::super::theme::{self, colors};
use super::side_by_side::{self, Compared};
use super::super::super::window::{Laid, LandArea, MapPanelState, Measured, OtherLands, ShownMap, SidePick};
use crate::capabilities::world_map::measures::surface_in_words;

const ROW_HEIGHT: f32 = 34.0;
const BOX_SIDE: f32 = 15.0;
/// How far the places of a game stand in from its name.
const INDENT: f32 = 16.0;
/// The list scrolls when it is longer than this part of the map it lies over.
const MOST_OF_HEIGHT: f32 = 0.46;
/// What the title, the sum and the buttons take beside the map.
const ROOM_AROUND_ROWS: f32 = 292.0;
/// So many names are written out before the others are counted.
const NAMED: usize = 3;
const SUM_SIZE: f32 = 26.0;
/// From here on a share of what belongs nowhere is worth a line.
const LEAST_ELSEWHERE: f64 = 0.005;

/// Something everybody can picture, and its size in square kilometres.
const PARK: (&str, f64) = ("Central Park", 3.41);
const ISLAND: (&str, f64) = ("Manhattan", 59.1);
/// Beyond so many parks the island says more.
const MOST_PARKS: f64 = 6.5;

/// A share of the land in square kilometres where they are known, and else in percent.
fn size_in_words(land: &LandArea, share: f64) -> String
{
    return land.whole.map_or_else(|| return percent(share), |whole| return surface_in_words(whole * share));
}

fn percent(share: f64) -> String
{
    return if share > 0.0 && share < 0.01 { "< 1%".to_string() } else { format!("{:.0}%", share * 100.0) };
}

/// `about 2.8 times Central Park` or `about 51% of Manhattan`.
fn beside_the_known(square_kilometres: f64) -> String
{
    let (parks, islands) = (square_kilometres / PARK.1, square_kilometres / ISLAND.1);
    return match square_kilometres
    {
        _ if parks < 0.95 => format!("about {} of {}", percent(parks), PARK.0),
        _ if parks <= MOST_PARKS => format!("about {parks:.1} times {}", PARK.0),
        _ if islands < 0.95 => format!("about {} of {}", percent(islands), ISLAND.0),
        _ => format!("about {islands:.1} times {}", ISLAND.0),
    };
}

/// `Los Santos + San Fierro + Las Venturas`, or `Los Santos + San Fierro + Bohan and 4 more`.
fn names_in_words(names: &[&str]) -> String
{
    let named = if names.len() > NAMED.saturating_add(1) { NAMED } else { names.len() };
    let written = names.iter().take(named).copied().collect::<Vec<&str>>().join(" + ");
    let more = names.len().saturating_sub(named);
    return if more == 0 { written } else { format!("{written} and {more} more") };
}

/// Draw it over a map without a list, while the map is about its places.
pub(super) fn land_card(ui: &egui::Ui, canvas: Rect, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut drawn = (None, false);
    let right = over_corner(ui, canvas, |ui| drawn = land(ui, canvas.height() * MOST_OF_HEIGHT, panel, map));
    panel.changes_beside = Some(right);
    return after(panel, drawn);
}

/// Draw it where the list beside the map is otherwise: nobody looks for a marker meanwhile,
/// and the map stays free.
pub(super) fn land_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    panel.land_is_beside_the_map();
    ui.add_space(4.0);
    let rows = (ui.available_height() - ROOM_AROUND_ROWS).max(3.0 * ROW_HEIGHT);
    let drawn = land(ui, rows, panel, map);
    return after(panel, drawn);
}

fn after(panel: &mut MapPanelState, (action, is_closed): (Option<MapAction>, bool)) -> Option<MapAction>
{
    if is_closed
    {
        panel.turn_land();
    }
    return action;
}

/// All of it, with a list that is no higher than `rows`. Returns what was chosen, and whether
/// it was closed.
fn land(ui: &mut egui::Ui, rows: f32, panel: &mut MapPanelState, map: &ShownMap) -> (Option<MapAction>, bool)
{
    let is_closed = head(ui);
    let action = match map.land_area()
    {
        None =>
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(ui, "Measuring the land\u{2026}"));
            });
            None
        }
        Some(None) =>
        {
            ui.add(egui::Label::new(theme::muted(ui, "This map has no picture on which its land could be measured.")).wrap());
            None
        }
        Some(Some(land)) => comparison(ui, rows, panel, map, land),
    };
    return (action, is_closed);
}

/// What it is about. Returns whether it was closed.
fn head(ui: &mut egui::Ui) -> bool
{
    let mut is_closed = false;
    ui.horizontal(|ui| {
        let (tile, on_tile) = ui.allocate_exact_size(vec2(SIGN_SIDE, SIGN_SIDE), Sense::hover());
        on_tile.explained(&hints::map::LAND_AREA);
        let accent = colors(ui).accent;
        ui.painter().circle_filled(tile.center(), SIGN_SIDE / 2.0, accent.gamma_multiply(0.22));
        Icon::Area.paint(ui.painter(), tile.center(), SIGN_SIDE * 0.72, accent);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            is_closed = icon_button(ui, Icon::Close, &hints::map::CLOSE_LAND).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(theme::strong(ui, "Land area", theme::SUBTITLE_SIZE)).truncate()).explained(&hints::map::LAND_AREA);
            });
        });
    });
    ui.add_space(4.0);
    return is_closed;
}

fn comparison(ui: &mut egui::Ui, rows: f32, panel: &mut MapPanelState, map: &ShownMap, land: &LandArea) -> Option<MapAction>
{
    let picked = panel.land_of_picked(land);
    let names: Vec<&str> = panel.outlined.iter().map(|area| return area.name.as_str()).collect();
    sum(ui, land, &names, picked);
    ui.add_space(8.0);
    if let Some(whole) = land.whole.filter(|_| return !panel.other_lands.games.is_empty() || panel.other_lands.is_comparing || panel.other_lands.is_open)
    {
        let count = panel.other_lands.games.len();
        let mut mode = if panel.other_lands.is_comparing { 2 } else if panel.other_lands.is_open { 1 } else { 0 };
        ui.horizontal(|ui| {
            choice(ui, &mut mode, 0, "This map", None).explained(&hints::map::LAND_PLACES);
            if count > 0
            {
                choice(ui, &mut mode, 1, "Other games", Some(count)).explained(&hints::map::LAND_OTHER_GAMES);
            }
            else if mode == 1
            {
                mode = 0;
            }
            choice(ui, &mut mode, 2, "Side by side", None).explained(&hints::map::LAND_SIDE_BY_SIDE);
        });
        panel.other_lands.is_open = mode == 1;
        panel.other_lands.is_comparing = mode == 2;
        ui.add_space(6.0);
        if panel.other_lands.is_comparing
        {
            return side_by_side_list(ui, rows, panel, map, land);
        }
        if panel.other_lands.is_open
        {
            let beside = whole * if names.is_empty() { 1.0 } else { picked };
            let area = egui::ScrollArea::vertical().id_salt("other_lands").max_height(rows);
            if let Some(laid) = show_faded_in_card(ui, area, |ui| return other_games(ui, &panel.other_lands, whole, beside)).inner
            {
                panel.other_lands.turn(laid);
            }
            return None;
        }
    }
    let mut chosen = None;
    let area = egui::ScrollArea::vertical().id_salt("map_land").max_height(rows);
    show_faded_in_card(ui, area, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let largest = land.compared.first().map_or(1.0, |place| return place.share).max(land.elsewhere);
        for place in &land.compared
        {
            let is_picked = names.contains(&place.name.as_str());
            if row(ui, land, (&place.name, place.share, largest), Some(is_picked)).explained(&hints::map::LAND_ROW).clicked()
            {
                chosen = Some(MapAction::OutlineToo(place.name.clone()));
            }
        }
        if land.elsewhere >= LEAST_ELSEWHERE
        {
            row(ui, land, ("Outside of these", land.elsewhere, largest), None).explained(&hints::map::LAND_ELSEWHERE);
        }
    });
    let has_picked = !names.is_empty();
    ui.add_space(6.0);
    let [mut is_swapped, mut is_cleared] = [false; 2];
    ui.add_enabled_ui(has_picked, |ui| {
        ui.horizontal(|ui| {
            is_swapped = labeled_button(ui, Icon::Undo, "Take the others", Weight::Plain).explained(&hints::map::LAND_OTHERS).clicked();
            is_cleared = labeled_button(ui, Icon::Close, "Clear", Weight::Plain).explained(&hints::map::LAND_CLEAR).clicked();
        });
    });
    if is_swapped
    {
        let others = land.compared.iter().map(|place| return place.name.as_str()).filter(|name| return !names.contains(name));
        let others: Vec<String> = others.map(str::to_string).collect();
        panel.pick_places(map, others.iter().map(String::as_str));
    }
    if is_cleared
    {
        panel.outlined.clear();
    }
    if land.has_water_in_it
    {
        ui.add(egui::Label::new(theme::muted(ui, "This map does not show what is water, so water counts too.")).wrap());
    }
    return chosen;
}

/// Places of this map or of another game, picked to stand side by side at one scale.
fn side_by_side_list(ui: &mut egui::Ui, rows: f32, panel: &mut MapPanelState, map: &ShownMap, land: &LandArea) -> Option<MapAction>
{
    let entries: Vec<Compared> = panel
        .other_lands
        .picked
        .iter()
        .map(|pick| return Compared { name: pick.name.clone(), shape: pick.shape.clone(), size_km2: pick.size })
        .collect();
    if entries.is_empty()
    {
        ui.add(egui::Label::new(theme::muted(ui, "Pick places below, of this map or of another game, to see them side by side at the same scale.")).wrap());
        ui.add_space(4.0);
    }
    else
    {
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
        side_by_side::draw_side_by_side(ui, strip, &entries);
        ui.add_space(2.0);
        if labeled_button(ui, Icon::Close, "Clear", Weight::Plain).clicked()
        {
            panel.other_lands.picked.clear();
        }
        ui.add_space(4.0);
    }
    let mut toggled: Option<SidePick> = None;
    let mut toggled_open: Option<Option<usize>> = None;
    let lands = &panel.other_lands;
    let area = egui::ScrollArea::vertical().id_salt("side_by_side_places").max_height(rows);
    show_faded_in_card(ui, area, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Label::new(theme::muted(ui, "This map")).wrap());
        let mut names: Vec<String> = land.compared.iter().map(|place| return place.name.clone()).collect();
        for name in map.district_names()
        {
            if !names.contains(&name)
            {
                names.push(name);
            }
        }
        for name in names
        {
            let Some(shape) = land.shape_of(map, &name) else
            {
                continue;
            };
            if ui.selectable_label(lands.is_picked(None, &name), &name).clicked()
            {
                toggled = Some(SidePick { source: None, name: name.clone(), shape, size: land.size_of(map, &name) });
            }
        }
        ui.add_space(6.0);
        for (number, game) in lands.games.iter().enumerate()
        {
            let Measured::Known(other) = &game.land else
            {
                ui.add(egui::Label::new(theme::muted(ui, format!("{}: measuring\u{2026}", game.name))).wrap());
                continue;
            };
            let is_open = lands.open_game == Some(number);
            let mark = if is_open { "\u{25be}" } else { "\u{25b8}" };
            if ui.selectable_label(is_open, format!("{mark} {} \u{b7} {}", game.name, surface_in_words(other.whole.size))).clicked()
            {
                toggled_open = Some((!is_open).then_some(number));
            }
            if !is_open
            {
                continue;
            }
            let named: Vec<&str> = other.places.iter().map(|place| return place.name.as_str()).collect();
            let every = other
                .places
                .iter()
                .chain(other.districts.iter().filter(|place| return !named.contains(&place.name.as_str())));
            for place in every
            {
                let name = format!("  {} \u{b7} {}", place.name, surface_in_words(place.size));
                if ui.selectable_label(lands.is_picked(Some(number), &place.name), name).clicked()
                {
                    toggled = Some(SidePick { source: Some(number), name: place.name.clone(), shape: place.shape.clone(), size: Some(place.size) });
                }
            }
        }
    });
    if let Some(open) = toggled_open
    {
        panel.other_lands.open_game = open;
    }
    if let Some(pick) = toggled
    {
        panel.other_lands.pick(pick);
    }
    return None;
}

/// The size of what is picked beside that of the rest, or of all land.
fn sum(ui: &mut egui::Ui, land: &LandArea, names: &[&str], picked: f64)
{
    let share = if names.is_empty() { 1.0 } else { picked };
    let title = if names.is_empty() { "The whole map".to_string() } else { names_in_words(names) };
    ui.add(egui::Label::new(theme::strong(ui, title, theme::BODY_SIZE)).wrap());
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, size_in_words(land, share), SUM_SIZE)).explained(&hints::map::LAND_SUM);
        if !names.is_empty() && land.whole.is_some()
        {
            ui.label(theme::muted(ui, format!("{} of the land", percent(share))));
        }
    });
    if let Some(whole) = land.whole
    {
        ui.label(theme::muted(ui, beside_the_known(whole * share)));
    }
    if names.is_empty()
    {
        ui.add(egui::Label::new(theme::muted(ui, "Pick places below or on the map to add them up.")).wrap());
        return;
    }
    ui.add_space(4.0);
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    // cast: allow a share is shown on a few hundred points
    paint_bar(ui.painter(), bar, share as f32, [colors(ui).accent, colors(ui).line]);
    ui.add_space(2.0);
    let rest = 1.0 - share;
    let beside = match (rest / share.max(f64::MIN_POSITIVE), share / rest.max(f64::MIN_POSITIVE))
    {
        _ if rest < 0.005 || share < 0.001 => String::new(),
        (larger, _) if larger >= 1.05 => format!(", {larger:.1} times as large"),
        (_, smaller) if smaller >= 1.05 => format!(", {smaller:.1} times smaller"),
        _ => ", just as large".to_string(),
    };
    let words = format!("The rest: {}{beside}", size_in_words(land, rest));
    ui.add(egui::Label::new(theme::muted(ui, words)).wrap()).explained(&hints::map::LAND_REST);
}

/// The other games with the size of their land, and the cities of the one that lies over the
/// map. `whole` is the land of this map and `beside` that of what is picked on it, both in
/// square kilometres. Returns what is to be laid over the map, or taken away.
fn other_games(ui: &mut egui::Ui, lands: &OtherLands, whole: f64, beside: f64) -> Option<Laid>
{
    ui.spacing_mut().item_spacing.y = 0.0;
    let known = lands.games.iter().filter_map(|game| return if let Measured::Known(land) = &game.land { Some(land.whole.size) } else { None });
    let largest = known.fold(whole, f64::max);
    let mut turned = None;
    for (number, game) in lands.games.iter().enumerate()
    {
        let land = match &game.land
        {
            Measured::Known(land) => land,
            Measured::NotYet | Measured::Unknown =>
            {
                let is_coming = matches!(game.land, Measured::NotYet);
                let size = if is_coming { "Measuring\u{2026}" } else { "No size known" }.to_string();
                paint_row(ui, &Row { name: &game.name, size, note: String::new(), filled: 0.0, picked: None, indent: 0.0 }).explained(&hints::map::LAND_OTHER_GAMES);
                continue;
            }
        };
        let is_open = lands.laid.is_some_and(|laid| return laid.game == number);
        let mut each = |ui: &mut egui::Ui, place: Option<usize>| {
            let sized = land.of(place);
            let laid = Laid { game: number, place };
            let name = if place.is_some() { sized.name.as_str() } else { game.name.as_str() };
            let indent = if place.is_some() { INDENT } else { 0.0 };
            let row = Row { name, size: surface_in_words(sized.size), note: times_in_words(sized.size / beside.max(f64::MIN_POSITIVE)), filled: sized.size / largest, picked: Some(lands.laid == Some(laid)), indent };
            if paint_row(ui, &row).explained(&hints::map::LAND_LAY).clicked()
            {
                turned = Some(laid);
            }
        };
        each(ui, None);
        for place in (0..land.places.len()).filter(|_| return is_open)
        {
            each(ui, Some(place));
        }
    }
    return turned;
}

/// `3.5\u{d7}` for something larger, and `24%` for something smaller.
fn times_in_words(times: f64) -> String
{
    return match times
    {
        _ if times < 0.995 => percent(times),
        _ if times < 9.95 => format!("{times:.1}\u{d7}"),
        _ => format!("{times:.0}\u{d7}"),
    };
}

/// A line of the list: a name with a box to pick it, its size with a note behind it, and a bar.
struct Row<'a>
{
    name: &'a str,
    size: String,
    note: String,
    /// How far the bar is filled, 0 to 1.
    filled: f64,
    /// Nothing for something that cannot be picked.
    picked: Option<bool>,
    indent: f32,
}

/// A place with a box to pick it, its size, and a bar beside the largest one. One that
/// cannot be picked has no box.
fn row(ui: &mut egui::Ui, land: &LandArea, (name, share, largest): (&str, f64, f64), picked: Option<bool>) -> egui::Response
{
    let note = if land.whole.is_some() { percent(share) } else { String::new() };
    return paint_row(ui, &Row { name, size: size_in_words(land, share), note, filled: share / largest.max(f64::MIN_POSITIVE), picked, indent: 0.0 });
}

fn paint_row(ui: &mut egui::Ui, row: &Row<'_>) -> egui::Response
{
    let Row { name, size, note, filled, picked, indent } = row;
    let sense = if picked.is_some() { Sense::click() } else { Sense::hover() };
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), sense);
    let is_picked = *picked == Some(true);
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, picked.is_some(), is_picked, format!("{name}, {size}")));
    let colors = colors(ui);
    let painter = ui.painter();
    if picked.is_some() && (response.hovered() || response.has_focus())
    {
        painter.rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let line = area.top() + 12.0;
    let left = area.left() + 4.0 + indent;
    if picked.is_some()
    {
        let mark = Rect::from_center_size(pos2(left + BOX_SIDE / 2.0, line), vec2(BOX_SIDE, BOX_SIDE));
        let corner = CornerRadius::same(4);
        if is_picked
        {
            painter.rect_filled(mark, corner, colors.accent);
            Icon::Check.paint(painter, mark.center(), BOX_SIDE * 0.86, colors.on_accent);
        }
        else
        {
            painter.rect_stroke(mark, corner, Stroke::new(1.3_f32, colors.muted), StrokeKind::Inside);
        }
    }
    let text = left + BOX_SIDE + 8.0;
    let right = area.right() - 6.0;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let of_all = painter.text(pos2(right, line), egui::Align2::RIGHT_CENTER, note, egui::FontId::proportional(theme::TINY_SIZE), colors.muted);
    let figure = painter.text(pos2(right - of_all.width().max(28.0) - 6.0, line), egui::Align2::RIGHT_CENTER, size, theme::strong_font(ui.style(), font.size), colors.text);
    let ink = if picked.is_some() { colors.text } else { colors.muted };
    let room = figure.left() - 8.0 - text;
    let galley = egui::WidgetText::from(egui::RichText::new(*name).color(ink)).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, font);
    painter.galley(pos2(text, line - galley.size().y / 2.0), galley, ink);
    let bar = Rect::from_min_max(pos2(text, area.bottom() - 10.0), pos2(right, area.bottom() - 6.0));
    let paint: Color32 = if is_picked { colors.accent } else { colors.muted.gamma_multiply(0.7) };
    // cast: allow a share is shown on a few hundred points
    paint_bar(painter, bar, *filled as f32, [paint, colors.line]);
    return if picked.is_some() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_size_is_told_beside_something_that_is_known()
    {
        let words = [1.7, 9.4, 30.3, 118.2].map(beside_the_known);
        assert_eq!(words, ["about 50% of Central Park", "about 2.8 times Central Park", "about 51% of Manhattan", "about 2.0 times Manhattan"]);
    }

    #[test]
    fn something_larger_is_told_in_times_and_something_smaller_in_percent()
    {
        assert_eq!([224.6, 9.96, 3.47, 1.0, 0.996, 0.241, 0.004].map(times_in_words), ["225\u{d7}", "10\u{d7}", "3.5\u{d7}", "1.0\u{d7}", "1.0\u{d7}", "24%", "< 1%"]);
    }

    #[test]
    fn a_few_names_are_written_out_and_the_others_counted()
    {
        assert_eq!(names_in_words(&["A", "B", "C", "D"]), "A + B + C + D", "one more is as short as its number");
        assert_eq!(names_in_words(&["A", "B", "C", "D", "E"]), "A + B + C and 2 more");
        assert_eq!(names_in_words(&["A"]), "A");
    }
}
