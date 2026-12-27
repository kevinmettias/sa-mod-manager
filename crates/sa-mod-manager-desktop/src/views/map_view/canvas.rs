//! The map itself: drag to move, wheel to zoom about the pointer, and markers
//! that show their name under the pointer and are selected with a click.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use super::MapAction;
use super::area_boundary::{boundary_note, draw_boundary};
use super::closed_areas::{closed_labels, draw_closed_areas, draw_closed_labels, barrier_marks};
use super::floating_windows::WindowsOverMap;
use super::ground_overlays::{draw_turf, draw_unseen, draw_turf_legend, is_turf_in_view, turf_legend, turf_note};
use super::hover_card::{bubble_hint, hint_at_mark, marker_hint};
use super::keys::map_keys;
use super::lettering::{NameChoice, Obstacles, draw_district_names, note, note_plate, note_within};
use super::mark_motion::beat;
use super::markers::{Hit, Marks};
use super::open_sea::draw_open_sea;
use super::own_pins::{draw_pins, marker_menu, pin_at, pin_text, place_menu};
use super::pointed::draw_pointed;
use super::route_line::{draw_route, draw_stop_numbers};
use super::view_controls::{OVERLAY_MARGIN, ControlPlates, PLATE_SIDE, ZOOM_STEP, corner_buttons, fold_button};
use super::super::super::theme::colors;
use super::super::super::window::{MapCamera, MapLook, MapPanelState, MapPicture, MarkerKey, ShownMap, TILE_SIDE};
use std::sync::Arc;
use crate::capabilities::world_map::PlayerPlace;

/// Zoom per point the wheel scrolls.
const WHEEL_ZOOM: f32 = 0.0025;

/// A frame that took longer moves the map no farther than this one.
const LONGEST_STEP: f32 = 0.05;

/// Half the size of the mark where the player saved.
pub(super) const PLAYER_MARK: f32 = 9.0;
const PLAYER_REACH: f32 = 4.0;
const PLAYER_COLOR: Color32 = Color32::from_rgb(40, 120, 235);

/// What is under the pointer.
enum Under
{
    Pin(u32, String),
    Mark(Hit),
    /// The name of a city or a district.
    Name(String),
}

pub(super) fn map_canvas(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let canvas = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(canvas, egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    let (Some(picture), Some(picture_size)) = (map.picture.clone(), map.picture_size()) else
    {
        painter.rect_filled(canvas, 0.0, colors(ui).sunken);
        note(&painter, canvas.center(), Align2::CENTER_CENTER, "There is no map picture. The text on the left says why.");
        return None;
    };
    let look = MapLook::of(panel.dimmed, ui.visuals().dark_mode);
    panel.stay_home(map, canvas, picture_size);
    let mut action = if panel.is_covered { None } else { map_keys(ui, panel, canvas, picture_size) };
    move_camera(ui, panel, &response, canvas, picture_size);
    panel.fit_if_wanted(map, canvas, picture_size);
    panel.outline_if_wanted(map, canvas, picture_size);
    let shown = glided_camera(ui, panel);
    let placed = shown.placed(canvas, picture_size);
    draw_open_sea(&painter, &picture, look, placed, colors(ui).sunken);
    draw_tiles(&painter, panel, &picture, look, placed);
    let marks = Marks::lay_out(panel, map, placed, shown.zoom).moving(ui.ctx(), map);
    if panel.unseen_covered
    {
        draw_unseen(&painter, &map.unseen, placed);
    }
    if !panel.turf_hidden
    {
        draw_turf(&painter, &map.turf, placed);
    }
    if !panel.closed_hidden
    {
        draw_closed_areas(&painter, &map.closed, placed);
    }
    let controls = ControlPlates::on(canvas, map);
    let windows = WindowsOverMap::of(ui.ctx(), panel, map);
    // Away from the gangs' ground their numbers would only cover the map.
    let turf = map.model.territories.as_ref().filter(|_| return !panel.turf_hidden);
    let turf_presence = ui.ctx().animate_bool(ui.id().with("turf_legend"), turf.is_some() && is_turf_in_view(&map.turf, placed, canvas));
    let legend = turf.filter(|_| return turf_presence > 0.0).zip(windows.floor(canvas));
    let legend = legend.and_then(|(turf, floor)| return turf_legend(ui, &painter, turf, canvas, floor));
    let top_note = TopNote::of(panel, map, canvas, &windows);
    let mut obstacles = Obstacles { marks: marks.covered(canvas), plates: controls.all().to_vec() };
    obstacles.plates.extend(top_note.iter().map(|note| return note.plate(&painter)));
    obstacles.plates.extend(windows.all());
    obstacles.plates.extend(legend.iter().map(|legend| return legend.plate));
    let closed_words = if panel.closed_hidden { Vec::new() } else { closed_labels(&painter, &map.closed, placed, &obstacles) };
    obstacles.plates.extend(closed_words.iter().map(|label| return label.plate));
    if !panel.closed_hidden
    {
        obstacles.marks.extend(barrier_marks(&map.closed, placed));
    }
    if let Some(area) = &panel.outlined
    {
        draw_boundary(&painter, area, placed, look);
    }
    let pointer = response.hover_pos();
    let under = pointer.and_then(|pointer| {
        return match pin_at(map, &panel.pins, placed, pointer)
        {
            Some(pin) => Some(Under::Pin(pin.id, pin_text(pin))),
            None => marks.at(pointer).map(Under::Mark),
        };
    });
    let choice = NameChoice {
        outlined: panel.outlined.as_ref().map(|area| return area.name.as_str()),
        pointer: pointer.filter(|_| return under.is_none() && !panel.calibrating),
        only_outlined: panel.names_hidden,
    };
    let name = draw_district_names(&painter, &map.districts, placed, &obstacles, look, choice);
    let under = under.or_else(|| return name.map(|name| return Under::Name(name.to_string())));
    if !panel.closed_hidden
    {
        draw_closed_labels(&painter, &map.closed, placed, closed_words);
    }

    if let Some(route) = &panel.route
    {
        draw_route(&painter, map, route, placed);
    }
    let hovered = if let Some(Under::Mark(hit)) = &under { Some(*hit) } else { None };
    marks.draw(&painter, panel, map, hovered);
    draw_pointed(&painter, panel, map, placed, marks.radius());
    if let Some(route) = &panel.route
    {
        draw_stop_numbers(&painter, map, route, placed, marks.radius());
    }
    draw_pins(&painter, map, &panel.pins, placed);
    let player = draw_players(&painter, map, placed, pointer);

    if response.secondary_clicked()
    {
        let pointer = response.interact_pointer_pos();
        panel.menu_place = pointer.and_then(|pointer| return map.world_at(picture_point(placed, pointer)));
        let hit = if let Some(Under::Mark(Hit::Marker(index))) = &under { map.model.markers.get(*index) } else { None };
        panel.menu_marker = hit.map(MarkerKey::of);
    }
    if let Some(place) = panel.menu_place
    {
        let marker = panel.menu_marker.as_ref().and_then(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
        response.context_menu(|ui| {
            if let Some(marker) = marker
            {
                action = marker_menu(ui, map, marker, panel.pins.hiding(marker)).or(action.take());
                ui.separator();
            }
            action = place_menu(ui, place).or(action.take());
        });
    }
    if response.clicked()
        && !panel.calibrating
        && let Some(Under::Mark(Hit::Bubble(index))) = &under
    {
        if let Some(bubble) = marks.bubbles.get(*index)
        {
            panel.camera.show_part(canvas, picture_size, bubble.part(), (shown.zoom * BUBBLE_ZOOM).min(BUBBLE_CLOSEST));
        }
    }
    else if response.clicked()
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
            Some(match &under
            {
                Some(Under::Pin(id, _)) => MapAction::SelectPin(*id),
                Some(Under::Mark(Hit::Marker(marker))) => MapAction::Select(*marker),
                Some(Under::Name(name)) => MapAction::Outline(name.clone()),
                Some(Under::Mark(Hit::Bubble(_))) | None => MapAction::Deselect,
            })
        };
    }
    if let Some(place) = pointer.and_then(|pointer| return map.world_at(picture_point(placed, pointer)))
    {
        place_note(&painter, panel, map, canvas, place);
    }
    if let Some((point, text)) = player
    {
        note(&painter, pos2(point.x, point.y - PLAYER_MARK * 2.0), Align2::CENTER_BOTTOM, &text);
    }
    if let Some(note) = top_note
    {
        note.draw(&painter);
    }
    if let Some(legend) = legend
    {
        let mut faded = painter.clone();
        faded.multiply_opacity(turf_presence);
        draw_turf_legend(ui, &faded, legend);
    }
    hover_text(&response, panel, map, &marks, under);
    if let Some(clicked) = corner_buttons(ui, panel, map, [canvas, Rect::from_min_size(Pos2::ZERO, picture_size)], &controls)
    {
        action = Some(clicked);
    }
    fold_button(ui, panel, &controls);
    return action;
}

/// How much closer a click on a bubble goes at the most, and how close.
const BUBBLE_ZOOM: f32 = 3.5;
const BUBBLE_CLOSEST: f32 = 8.0;

/// What to show on the way to where the camera was sent.
fn glided_camera(ui: &egui::Ui, panel: &mut MapPanelState) -> MapCamera
{
    if ui.style().animation_time <= 0.0
    {
        panel.glide.arrive();
    }
    let seconds = ui.input(|input| return input.stable_dt).min(LONGEST_STEP);
    let shown = panel.glide.follow(panel.camera, seconds);
    if panel.glide.is_moving(panel.camera)
    {
        ui.ctx().request_repaint();
    }
    return shown;
}

fn hover_text(response: &egui::Response, panel: &MapPanelState, map: &ShownMap, marks: &Marks, under: Option<Under>)
{
    let response = response.clone();
    if panel.calibrating
    {
        response.on_hover_cursor(egui::CursorIcon::Crosshair);
        return;
    }
    if response.dragged()
    {
        response.on_hover_cursor(egui::CursorIcon::Grabbing);
        return;
    }
    let Some(under) = under else
    {
        return;
    };
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let mark = if let Under::Mark(hit) = &under { marks.room_of(*hit) } else { None };
    match under
    {
        Under::Pin(_, text) =>
        {
            response.on_hover_text_at_pointer(text);
        }
        Under::Mark(Hit::Marker(index)) =>
        {
            if let Some((marker, mark)) = map.model.markers.get(index).zip(mark)
            {
                let note = panel.pins.note(&marker.category, &marker.item_id);
                hint_at_mark(&response, egui::Id::new(("marker", index)), mark, |ui| marker_hint(ui, map, marker, note));
            }
        }
        Under::Mark(Hit::Bubble(index)) =>
        {
            if let Some((bubble, mark)) = marks.bubbles.get(index).zip(mark)
            {
                let front = bubble.spots.first().map(|spot| return spot.front);
                hint_at_mark(&response, egui::Id::new(("bubble", front)), mark, |ui| bubble_hint(ui, map, bubble));
            }
        }
        // With the line under the name, the hand says that it can be clicked.
        Under::Name(_) =>
        {
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
}

/// Where the pointer is in the game's world, in the lower left corner.
fn place_note(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, canvas: Rect, place: [f64; 2])
{
    let [x, y] = place;
    let corner = pos2(canvas.left() + OVERLAY_MARGIN, canvas.bottom() - OVERLAY_MARGIN);
    let text = match map.model.district_at(place)
    {
        Some(district) => format!("{district}   {x:.0}, {y:.0}"),
        None => format!("{x:.0}, {y:.0}"),
    };
    let mut plate = note(painter, corner, Align2::LEFT_BOTTOM, &text);
    let turf = if panel.turf_hidden { None } else { turf_note(map, place) };
    let closed = map.model.closed_at(place);
    let closed = closed.map(|area| return format!("{} {}: {}", area.name, area.end_in_words(), area.effect_in_words()));
    for text in turf.into_iter().chain(closed)
    {
        plate = note(painter, pos2(plate.left(), plate.top() - 6.0), Align2::LEFT_BOTTOM, &text);
    }
}

fn move_camera(ui: &egui::Ui, panel: &mut MapPanelState, response: &egui::Response, canvas: Rect, picture: Vec2)
{
    if response.dragged()
    {
        panel.glide.by_hand(&mut panel.camera, |camera| camera.drag(canvas, picture, response.drag_delta()));
    }
    let Some(pointer) = response.hover_pos() else
    {
        return;
    };
    if response.double_clicked()
    {
        panel.camera.zoom_about(canvas, picture, pointer, ZOOM_STEP);
        return;
    }
    let (scrolled, pinched) = ui.input(|input| return (input.smooth_scroll_delta.y, input.zoom_delta()));
    let factor = (scrolled * WHEEL_ZOOM).exp() * pinched;
    if (factor - 1.0).abs() > f32::EPSILON
    {
        panel.glide.by_hand(&mut panel.camera, |camera| camera.zoom_about(canvas, picture, pointer, factor));
    }
}

pub(super) fn draw_tiles(painter: &egui::Painter, panel: &mut MapPanelState, picture: &Arc<MapPicture>, look: MapLook, placed: Rect)
{
    let context = painter.ctx();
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
    let mut in_sight: Vec<(Rect, [usize; 2])> = Vec::new();
    for row in 0..height.div_ceil(TILE_SIDE)
    {
        for column in 0..width.div_ceil(TILE_SIDE)
        {
            let left = column.saturating_mul(TILE_SIDE);
            let top = row.saturating_mul(TILE_SIDE);
            let right = left.saturating_add(TILE_SIDE).min(width);
            let bottom = top.saturating_add(TILE_SIDE).min(height);
            let area = Rect::from_min_max(snapped(left, top), snapped(right, bottom));
            if area.intersects(painter.clip_rect())
            {
                in_sight.push((area, [column, row]));
            }
        }
    }
    // A frame has only so much time for new tiles: the middle gets sharp first.
    let middle = painter.clip_rect().center();
    in_sight.sort_by(|(one, _), (other, _)| return one.center().distance_sq(middle).total_cmp(&other.center().distance_sq(middle)));
    panel.textures.begin(picture, look);
    for (area, [column, row]) in in_sight
    {
        if let Some((texture, part)) = panel.textures.part(context, picture, (level, column, row))
        {
            painter.image(texture, area, part, Color32::WHITE);
        }
    }
    if panel.textures.finish()
    {
        context.request_repaint();
    }
}

/// Mark where the player was when the game was saved. Returns what to say about
/// the one under the pointer, and where.
pub(super) fn draw_players(painter: &egui::Painter, map: &ShownMap, placed: Rect, pointer: Option<Pos2>) -> Option<(Pos2, String)>
{
    let mut hinted = None;
    // The one who is played comes first in the list, and is drawn over the others.
    for player in map.model.players.iter().rev()
    {
        let Some(point) = map.place_of(player.world).map(|point| return placed.lerp_inside(point.to_vec2())) else
        {
            continue;
        };
        painter.circle_filled(point, PLAYER_MARK * 2.2, PLAYER_COLOR.gamma_multiply(0.28));
        let place = (player.name.as_deref(), player.world.map(f64::to_bits));
        if let Some(part) = beat(painter.ctx(), egui::Id::new("map_player_beat"), place)
        {
            painter.circle_filled(point, PLAYER_MARK * (1.0 + part * 3.2), PLAYER_COLOR.gamma_multiply(0.45 * (1.0 - part)));
        }
        painter.circle_filled(pos2(point.x, point.y + 1.0), PLAYER_MARK + 2.0, Color32::from_black_alpha(110));
        let (fill, ring) = if player.is_played { (PLAYER_COLOR, Color32::WHITE) } else { (Color32::WHITE, PLAYER_COLOR) };
        painter.circle(point, PLAYER_MARK, fill, Stroke::new(3.0_f32, ring));
        if pointer.is_some_and(|pointer| return pointer.distance(point) <= PLAYER_MARK + PLAYER_REACH)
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
    if !player.is_played
    {
        return format!("{who} was last here{area}");
    }
    return format!("{who} saved here{area}");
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

/// The note in the upper left corner of the map, beside its card.
struct TopNote
{
    corner: Pos2,
    widest: f32,
    text: String,
}

impl TopNote
{
    /// What is worth saying there, the most urgent first.
    fn of(panel: &MapPanelState, map: &ShownMap, canvas: Rect, windows: &WindowsOverMap) -> Option<Self>
    {
        let markers = &map.model.markers;
        let text = if let Some(notice) = &panel.notice
        {
            notice.clone()
        }
        else if panel.calibrating
        {
            panel.selected_marker(map).map_or_else(
                || return "Pick a marker in the list first.".to_string(),
                |marker| return format!("Click where \"{}\" belongs.", marker.item_name),
            )
        }
        else if let Some(area) = &panel.outlined
        {
            boundary_note(map, area)
        }
        else if !markers.is_empty() && !markers.iter().any(|marker| return marker.world.is_some())
        {
            // Without any marker the sidebar gives the package's own reason.
            "Nothing gives positions for these markers, so they are only listed. The notes on the left say more.".to_string()
        }
        else
        {
            return None;
        };
        let corner = pos2(canvas.left() + OVERLAY_MARGIN + PLATE_SIDE + 8.0, canvas.top() + OVERLAY_MARGIN);
        let (corner, room) = windows.place_beside_card(corner, canvas);
        return Some(Self { corner, widest: room.min(canvas.width() * 0.6), text });
    }

    fn plate(&self, painter: &egui::Painter) -> Rect
    {
        return note_plate(painter, self.corner, Align2::LEFT_TOP, &self.text, self.widest);
    }

    fn draw(&self, painter: &egui::Painter)
    {
        note_within(painter, self.corner, Align2::LEFT_TOP, &self.text, self.widest);
    }
}

#[cfg(test)]
mod tests;
