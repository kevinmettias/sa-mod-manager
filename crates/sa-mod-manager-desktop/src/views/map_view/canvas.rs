//! The map itself: drag to move, wheel to zoom about the pointer, and markers
//! that show their name under the pointer and are selected with a click.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use super::MapAction;
use super::keys::{KEYS_HINT, map_keys};
use super::own_pins::{draw_pins, pin_at, pin_text, place_menu};
use super::place::Place;
use super::route_line::{draw_route, draw_stop_numbers};
use super::super::state_marks::{CategoryMark, ending_ring, marker_color, paint_symbol, state_word};
use super::super::super::window::{MapPanelState, MapPicture, ShownMap, TILE_SIDE};
use std::sync::Arc;
use crate::capabilities::world_map::{MapMarker, MarkerState, PlayerPlace};

/// The sea around the picture, the same in both themes.
const BACKDROP: Color32 = Color32::from_rgb(24, 28, 36);

const NOTE_COLOR: Color32 = Color32::from_rgb(225, 228, 235);

/// Zoom per point the wheel scrolls.
const WHEEL_ZOOM: f32 = 0.0025;

/// One press of a zoom button, or a double click.
const ZOOM_STEP: f32 = 1.6;

const SMALLEST_MARKER: f32 = 5.0;
const LARGEST_MARKER: f32 = 12.0;
/// From this size on, a marker is a badge with its category's symbol.
const SYMBOL_MARKER: f32 = 7.5;

/// From this zoom on, a place with several items shows how many are missing.
const COUNT_ZOOM: f32 = 1.6;
/// How many missing items the hint at the pointer names.
const NAMED_MISSING: usize = 8;
/// How far beside a marker the pointer still finds it.
const MARKER_REACH: f32 = 4.0;

/// Half the size of the mark where the player saved.
const PLAYER_MARK: f32 = 8.0;
const PLAYER_COLOR: Color32 = Color32::from_rgb(40, 120, 235);

const BUTTON_SIDE: f32 = 28.0;
const OVERLAY_MARGIN: f32 = 12.0;

pub(super) fn map_canvas(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let canvas = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(canvas, egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    painter.rect_filled(canvas, 0.0, BACKDROP);
    let Some(picture) = map.picture.clone() else
    {
        note(&painter, canvas.center(), Align2::CENTER_CENTER, "There is no map picture. The text on the left says why.");
        return None;
    };
    let [width, height] = picture.size();
    // cast: allow a picture side is far below what an f32 holds exactly
    let picture_size = vec2(width as f32, height as f32);
    let mut action = if panel.is_covered { None } else { map_keys(ui, panel, canvas, picture_size) };
    move_camera(ui, panel, &response, canvas, picture_size);
    panel.fit_if_wanted(map, canvas, picture_size);
    let placed = panel.camera.placed(canvas, picture_size);
    draw_tiles(ui.ctx(), &painter, panel, &picture, placed);

    let radius = (SMALLEST_MARKER + panel.camera.zoom).min(LARGEST_MARKER);
    let on_screen = |marker: &MapMarker| -> Option<Pos2> {
        return map.place(marker).map(|point| return placed.lerp_inside(point.to_vec2()));
    };
    if let Some(route) = &panel.route
    {
        draw_route(&painter, map, route, placed);
    }
    draw_markers(&painter, panel, map, radius, &on_screen);
    if let Some(route) = &panel.route
    {
        draw_stop_numbers(&painter, map, route, placed, radius);
    }
    draw_pins(&painter, map, &panel.pins, placed);
    let player = draw_players(&painter, map, placed, response.hover_pos());
    let hovered = response
        .hover_pos()
        .and_then(|pointer| return nearest_marker(panel, map, pointer, radius + MARKER_REACH, &on_screen));
    let pin = response.hover_pos().and_then(|pointer| return pin_at(map, &panel.pins, placed, pointer));
    let pin = pin.map(|pin| return (pin.id, pin_text(pin)));

    if response.secondary_clicked()
    {
        let pointer = response.interact_pointer_pos();
        panel.menu_place = pointer.and_then(|pointer| return map.world_at(picture_point(placed, pointer)));
    }
    if let Some(place) = panel.menu_place
    {
        response.context_menu(|ui| action = place_menu(ui, place).or(action.take()));
    }
    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        action = if panel.calibrating
        {
            placed
                .contains(pointer)
                .then(|| return MapAction::PlaceSelected(picture_point(placed, pointer)))
        }
        else
        {
            Some(match (&pin, hovered)
            {
                (Some((id, _)), _) => MapAction::SelectPin(*id),
                (None, Some(marker)) => MapAction::Select(marker),
                (None, None) => MapAction::Deselect,
            })
        };
    }
    let place_under_pointer = response.hover_pos().and_then(|pointer| {
        return map.world_at(picture_point(placed, pointer));
    });
    if let Some([x, y]) = place_under_pointer
    {
        let corner = pos2(canvas.left() + OVERLAY_MARGIN, canvas.bottom() - OVERLAY_MARGIN);
        note(&painter, corner, Align2::LEFT_BOTTOM, &format!("{x:.0}, {y:.0}"));
    }
    if let Some((point, text)) = player
    {
        note(&painter, pos2(point.x, point.y - PLAYER_MARK * 2.0), Align2::CENTER_BOTTOM, &text);
    }
    top_note(&painter, panel, map, canvas);
    if panel.calibrating
    {
        response.on_hover_cursor(egui::CursorIcon::Crosshair);
    }
    else if let Some((_, text)) = pin
    {
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text_at_pointer(text);
    }
    else if let Some(marker) = hovered.and_then(|index| return map.model.markers.get(index))
    {
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui_at_pointer(|ui| {
            marker_hint(ui, map, marker);
            if let Some(text) = panel.pins.note(&marker.category, &marker.item_id)
            {
                ui.separator();
                ui.label(text);
            }
        });
    }
    zoom_buttons(ui, panel, canvas, picture_size);
    fold_button(ui, panel, canvas);
    return action;
}

/// What is under the pointer: one item with its state, or a place with what is
/// missing there.
fn marker_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker)
{
    let place = Place::of(map, marker);
    if !place.is_shared()
    {
        ui.strong(&marker.item_name);
        ui.label(format!("{} - {}", map.category_name(&marker.category), state_word(marker.state)));
        if let Some(area) = &marker.area
        {
            ui.weak(area);
        }
        if let Some(standing) = marker.standing.as_ref().filter(|standing| return standing.hint().is_some())
        {
            ui.label(standing.in_words());
        }
        return;
    }
    let name = place.name(marker);
    ui.strong(name);
    ui.label(format!("{} - {}", map.category_name(&marker.category), place.summary()));
    let missing = place.items.iter().filter(|(_, item)| return item.state == MarkerState::Missing);
    for (_, item) in missing.take(NAMED_MISSING)
    {
        ui.weak(own_part(&item.item_name, name));
    }
    if place.count(MarkerState::Missing) > NAMED_MISSING
    {
        ui.weak("...");
    }
}

/// What an item's name says beyond the name of its place.
pub(super) fn own_part<'a>(item: &'a str, place: &str) -> &'a str
{
    let own = item.strip_prefix(place).unwrap_or(item).trim_start_matches([',', ':', ' ']);
    return if own.is_empty() { item } else { own };
}

fn move_camera(ui: &egui::Ui, panel: &mut MapPanelState, response: &egui::Response, canvas: Rect, picture: Vec2)
{
    if response.dragged()
    {
        panel.camera.drag(canvas, picture, response.drag_delta());
    }
    let Some(pointer) = response.hover_pos() else
    {
        return;
    };
    let (scrolled, pinched) = ui.input(|input| return (input.smooth_scroll_delta.y, input.zoom_delta()));
    let mut factor = (scrolled * WHEEL_ZOOM).exp() * pinched;
    if response.double_clicked()
    {
        factor *= ZOOM_STEP;
    }
    if (factor - 1.0).abs() > f32::EPSILON
    {
        panel.camera.zoom_about(canvas, picture, pointer, factor);
    }
}

fn draw_tiles(
    context: &egui::Context,
    painter: &egui::Painter,
    panel: &mut MapPanelState,
    picture: &Arc<MapPicture>,
    placed: Rect,
)
{
    let sharpness = context.pixels_per_point();
    let [full_width, _] = picture.size();
    // cast: allow picture and tile sides are far below what an f32 holds exactly
    let level = picture.level_for(placed.width() * sharpness / full_width as f32);
    let [width, height] = picture.level_size(level);
    // Neighbouring tiles meet on whole screen pixels, so no gap shows between them.
    let snapped = |column: usize, row: usize| -> Pos2 {
        let corner = placed.lerp_inside(vec2(column as f32 / width as f32, row as f32 / height as f32));
        return pos2((corner.x * sharpness).round() / sharpness, (corner.y * sharpness).round() / sharpness);
    };
    panel.textures.begin(picture);
    for row in 0..height.div_ceil(TILE_SIDE)
    {
        for column in 0..width.div_ceil(TILE_SIDE)
        {
            let left = column.saturating_mul(TILE_SIDE);
            let top = row.saturating_mul(TILE_SIDE);
            let right = left.saturating_add(TILE_SIDE).min(width);
            let bottom = top.saturating_add(TILE_SIDE).min(height);
            let area = Rect::from_min_max(snapped(left, top), snapped(right, bottom));
            if !area.intersects(painter.clip_rect())
            {
                continue;
            }
            let Some((texture, [tile_width, tile_height])) =
                panel.textures.tile(context, picture, (level, column, row))
            else
            {
                continue;
            };
            // Leave the one-pixel border out of the drawn part.
            let bordered = vec2(tile_width as f32 + 2.0, tile_height as f32 + 2.0);
            let inner = Rect::from_min_max(
                pos2(1.0 / bordered.x, 1.0 / bordered.y),
                pos2(1.0 - 1.0 / bordered.x, 1.0 - 1.0 / bordered.y),
            );
            painter.image(texture, area, inner, Color32::WHITE);
        }
    }
    panel.textures.finish();
}

/// Mark where the player was when the game was saved. Returns what to say about
/// the one under the pointer, and where.
fn draw_players(painter: &egui::Painter, map: &ShownMap, placed: Rect, pointer: Option<Pos2>) -> Option<(Pos2, String)>
{
    let mut hinted = None;
    for player in &map.model.players
    {
        let Some(point) = map.place_of(player.world).map(|point| return placed.lerp_inside(point.to_vec2())) else
        {
            continue;
        };
        painter.circle_filled(point, PLAYER_MARK + 3.0, Color32::from_black_alpha(130));
        painter.circle_filled(point, PLAYER_MARK, Color32::WHITE);
        painter.circle_filled(point, PLAYER_MARK - 2.5, PLAYER_COLOR);
        if pointer.is_some_and(|pointer| return pointer.distance(point) <= PLAYER_MARK + MARKER_REACH)
        {
            hinted = Some((point, player_text(player)));
        }
    }
    return hinted;
}

/// Where the player is, in words: `Niko saved here, in Hove Beach`.
pub(super) fn player_text(player: &PlayerPlace) -> String
{
    let area = player.area.as_ref().map(|area| return format!(", in {area}")).unwrap_or_default();
    if player.is_start
    {
        return format!("The game goes on from here{area}");
    }
    let who = player.name.as_deref().unwrap_or("You");
    return format!("{who} saved here{area}");
}

/// Done markers lie below unknown and missing ones; the selected one is on top.
fn draw_markers(
    painter: &egui::Painter,
    panel: &MapPanelState,
    map: &ShownMap,
    radius: f32,
    on_screen: &impl Fn(&MapMarker) -> Option<Pos2>,
)
{
    let area = painter.clip_rect().expand(LARGEST_MARKER);
    // What the story does not let be done now lies below what can be.
    let layers = [(MarkerState::Done, false), (MarkerState::Unknown, true), (MarkerState::Missing, true),
        (MarkerState::Unknown, false), (MarkerState::Missing, false)];
    for (state, is_shut) in layers
    {
        let of_layer = |marker: &&MapMarker| return marker.state == state && marker.is_shut() == is_shut && panel.shows(marker);
        for marker in map.model.markers.iter().filter(of_layer)
        {
            let Some(point) = on_screen(marker).filter(|point| return area.contains(*point)) else
            {
                continue;
            };
            paint_marker(painter, map, marker, point, radius);
            if panel.pins.note(&marker.category, &marker.item_id).is_some()
            {
                painter.circle(pos2(point.x - radius * 0.8, point.y - radius * 0.8), 2.5, NOTE_COLOR, Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }
    if panel.camera.zoom >= COUNT_ZOOM
    {
        draw_missing_counts(painter, panel, map, radius, on_screen);
    }
    if let Some(marker) = panel.selected_marker(map)
        && let Some(point) = on_screen(marker)
    {
        painter.circle_stroke(point, radius + 7.0, Stroke::new(5.0_f32, Color32::from_black_alpha(150)));
        painter.circle_stroke(point, radius + 7.0, Stroke::new(2.5_f32, Color32::WHITE));
        paint_marker(painter, map, marker, point, radius + 1.0);
    }
}

/// How many shown items are missing at each place that has more than one.
fn draw_missing_counts(
    painter: &egui::Painter,
    panel: &MapPanelState,
    map: &ShownMap,
    radius: f32,
    on_screen: &impl Fn(&MapMarker) -> Option<Pos2>,
)
{
    let mut places: std::collections::HashMap<[u64; 2], (usize, &MapMarker)> = std::collections::HashMap::new();
    let missing = map.model.markers.iter().filter(|marker| return marker.state == MarkerState::Missing && panel.shows(marker));
    for marker in missing
    {
        let Some(world) = marker.world else
        {
            continue;
        };
        let place = places.entry(world.map(f64::to_bits)).or_insert((0, marker));
        place.0 = place.0.saturating_add(1);
    }
    let area = painter.clip_rect();
    for (count, marker) in places.into_values().filter(|(count, _)| return *count > 1)
    {
        let Some(point) = on_screen(marker).filter(|point| return area.contains(*point)) else
        {
            continue;
        };
        let galley = painter.layout_no_wrap(count.to_string(), FontId::proportional(11.0), NOTE_COLOR);
        let corner = pos2(point.x + radius * 0.6, point.y - radius * 0.6 - galley.size().y);
        let plate = Rect::from_min_size(corner, galley.size()).expand2(vec2(3.0, 0.0));
        painter.rect_filled(plate, 4.0, Color32::from_black_alpha(200));
        painter.galley(corner, galley, NOTE_COLOR);
    }
}

/// From afar a marker is the sign of its category; closer it is a badge with
/// the category's symbol, when the package gives one.
fn paint_marker(painter: &egui::Painter, map: &ShownMap, marker: &MapMarker, point: Pos2, radius: f32)
{
    let color = marker_color(marker);
    if let Some(ring) = ending_ring(marker)
    {
        painter.circle_stroke(point, radius + 2.5, ring);
    }
    match symbol_of(map, &marker.category)
    {
        Some(symbol) if radius >= SYMBOL_MARKER => paint_symbol(painter, point, radius, color, symbol),
        _ => mark_of(map, marker).paint(painter, point, radius.min(SYMBOL_MARKER + 1.5), color),
    }
}

/// The character that stands for a category.
pub(super) fn symbol_of<'m>(map: &'m ShownMap, category: &str) -> Option<&'m str>
{
    return map.model.layout.symbols.get(category).map(String::as_str);
}

pub(super) fn mark_of(map: &ShownMap, marker: &MapMarker) -> CategoryMark
{
    let layers = &map.model.layout.layers;
    return CategoryMark::of_category(
        layers.iter().position(|layer| return layer.category == marker.category).unwrap_or(0),
    );
}

/// The visible marker closest to `pointer`, within `reach` of it. Of several at
/// one place it is one that is missing, if any is.
fn nearest_marker(
    panel: &MapPanelState,
    map: &ShownMap,
    pointer: Pos2,
    reach: f32,
    on_screen: &impl Fn(&MapMarker) -> Option<Pos2>,
) -> Option<usize>
{
    let mut nearest: Option<(f32, bool, usize)> = None;
    for (index, marker) in map.model.markers.iter().enumerate()
    {
        if !panel.shows(marker)
        {
            continue;
        }
        let Some(distance) = on_screen(marker).map(|point| return point.distance(pointer)) else
        {
            continue;
        };
        let is_missing = marker.state == MarkerState::Missing;
        let is_nearer = nearest.is_none_or(|(best, was_missing, _)| {
            return distance < best || (distance <= best && is_missing && !was_missing);
        });
        if distance <= reach && is_nearer
        {
            nearest = Some((distance, is_missing, index));
        }
    }
    return nearest.map(|(_, _, index)| return index);
}

/// Where a place on the screen lies in the picture: (0, 0) is its top left
/// corner and (1, 1) its bottom right one.
fn picture_point(placed: Rect, screen: Pos2) -> Pos2
{
    return pos2(
        (screen.x - placed.left()) / placed.width(),
        (screen.y - placed.top()) / placed.height(),
    );
}

/// What the map has to say: the answer to the last action, the calibration
/// step, or that a category has no positions.
fn top_note(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, canvas: Rect)
{
    let corner = pos2(canvas.left() + OVERLAY_MARGIN * 2.0 + BUTTON_SIDE, canvas.top() + OVERLAY_MARGIN);
    if let Some(text) = &panel.notice
    {
        note(painter, corner, Align2::LEFT_TOP, text);
        return;
    }
    if panel.calibrating
    {
        let text = panel.selected_marker(map).map_or_else(
            || return "Pick a marker in the list first.".to_string(),
            |marker| return format!("Click where \"{}\" belongs.", marker.item_name),
        );
        note(painter, corner, Align2::LEFT_TOP, &text);
        return;
    }
    // Without any marker the sidebar gives the package's own reason.
    let has_markers = !map.model.markers.is_empty();
    if has_markers && !map.model.markers.iter().any(|marker| return marker.world.is_some())
    {
        let text = "Nothing gives positions for these markers, so they are only listed. The notes on the left say more.";
        note(painter, corner, Align2::LEFT_TOP, text);
    }
}

/// Text on a dark plate, readable on any part of the picture.
fn note(painter: &egui::Painter, position: Pos2, anchor: Align2, text: &str)
{
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(14.0), NOTE_COLOR);
    let area = anchor.anchor_size(position, galley.size());
    painter.rect_filled(area.expand2(vec2(8.0, 5.0)), 4.0, Color32::from_black_alpha(190));
    painter.galley(area.min, galley, NOTE_COLOR);
}

/// Folds the list away and brings it back.
fn fold_button(ui: &mut egui::Ui, panel: &mut MapPanelState, canvas: Rect)
{
    let corner = pos2(canvas.left() + OVERLAY_MARGIN, canvas.top() + OVERLAY_MARGIN);
    let (text, hint) = if panel.list_folded { ("⏵", "Show the list (L)") } else { ("⏴", "Give the map the whole width (L)") };
    let area = Rect::from_min_size(corner, Vec2::splat(BUTTON_SIDE));
    if ui.put(area, egui::Button::new(text)).on_hover_text(hint).clicked()
    {
        panel.list_folded = !panel.list_folded;
    }
}

fn zoom_buttons(ui: &mut egui::Ui, panel: &mut MapPanelState, canvas: Rect, picture: Vec2)
{
    let inset = BUTTON_SIDE + OVERLAY_MARGIN;
    let mut corner = pos2(canvas.right() - inset, canvas.bottom() - inset);
    let whole = format!("Show the whole map\n{KEYS_HINT}");
    let buttons = [("⛶", whole.as_str(), None), ("−", "Zoom out", Some(1.0 / ZOOM_STEP)), ("+", "Zoom in", Some(ZOOM_STEP))];
    for (text, hint, factor) in buttons
    {
        let area = Rect::from_min_size(corner, Vec2::splat(BUTTON_SIDE));
        if ui.put(area, egui::Button::new(text)).on_hover_text(hint).clicked()
        {
            match factor
            {
                Some(factor) => panel.camera.zoom_about(canvas, picture, canvas.center(), factor),
                None => panel.camera = Default::default(),
            }
        }
        corner.y -= BUTTON_SIDE + 4.0;
    }
}

#[cfg(test)]
mod tests;
