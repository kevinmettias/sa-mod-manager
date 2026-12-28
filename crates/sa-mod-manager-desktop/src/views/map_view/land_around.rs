//! The land around the save, on the Overview and under the checklist: where the
//! player saved and the things that a list beside it names, each with its name
//! where they are few. A click on one opens the map there.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use super::canvas::{PlayerMarks, draw_tiles};
use super::hover_card::marker_hint;
use super::lettering::{NameChoice, draw_district_names, note, note_size};
use super::name_motion::NameMotion;
use super::name_room::Obstacles;
use super::markers::{HOVER_GROWTH, draw_marker};
use super::open_sea::draw_open_sea;
use super::super::cards::{card, heading};
use super::super::completion_tab::map_link;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::super::state::UiTab;
use super::super::super::theme::{self, colors};
use super::super::super::window::{ManagerWindow, MapLook, MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;

const LEAST_HEIGHT: f32 = 300.0;

/// Taller than this share of its width the picture shows more sea than places.
const MOST_OF_WIDTH: f32 = 1.2;

/// What the heading and the edge of the card take from the height.
const AROUND_PICTURE: f32 = 78.0;

/// The least room for the card with the picture in it.
pub(in super::super) const LEAST_LAND: f32 = LEAST_HEIGHT + AROUND_PICTURE;

const MARK_RADIUS: f32 = 13.0;

/// More marks than this have no names beside them, and are smaller.
const MOST_NAMES: usize = 14;
const SMALL_MARK: f32 = 9.0;

/// The room around the player's mark that no name covers.
const PLAYER_ROOM: f32 = 34.0;

/// How far a name stands from its mark.
const NAME_GAP: f32 = 7.0;

/// Around a single place there is still this much of the picture to see.
const LEAST_PART: f32 = 0.12;

/// No closer than this, where the picture has nothing more to show.
const CLOSEST: f32 = 7.0;

/// What a click on the card does.
enum Opened
{
    Map,
    Marker(MarkerKey),
}

/// The part of the picture that has all these points in it, 0 to 1 on both axes.
fn part_around(points: &[Pos2]) -> Option<Rect>
{
    let first = points.first()?;
    let mut part = Rect::from_min_max(*first, *first);
    for point in points
    {
        part.extend_with(*point);
    }
    let least = vec2((LEAST_PART - part.width()).max(0.0) / 2.0, (LEAST_PART - part.height()).max(0.0) / 2.0);
    return Some(part.expand2(least));
}

/// Where the name of a mark stands: beside it, or where nothing else is.
fn place_of_name(canvas: Rect, mark: Pos2, letters: egui::Vec2, taken: &[Rect]) -> Option<(Pos2, Align2)>
{
    let away = MARK_RADIUS + NAME_GAP;
    let sides = [
        (pos2(mark.x + away, mark.y), Align2::LEFT_CENTER),
        (pos2(mark.x - away, mark.y), Align2::RIGHT_CENTER),
        (pos2(mark.x, mark.y - away), Align2::CENTER_BOTTOM),
        (pos2(mark.x, mark.y + away), Align2::CENTER_TOP),
    ];
    return sides.into_iter().find(|(at, anchor)| {
        let area = anchor.anchor_size(*at, letters);
        return canvas.shrink(NAME_GAP).contains_rect(area) && !taken.iter().any(|other| return other.intersects(area));
    });
}

impl ManagerWindow
{
    /// Whether the Overview has a map to show, or is about to.
    pub(in super::super) fn has_land_to_show(&self) -> bool
    {
        return match &self.map_panel.map
        {
            Some(map) => map.picture.is_some(),
            None => self.map_panel.is_loading(),
        };
    }

    /// The card with the land around the save and these places, as tall as `room`
    /// where that is enough. Its title is about the save unless there is another.
    pub(in super::super) fn land_around(&mut self, ui: &mut egui::Ui, room: f32, title: Option<&str>, places: &[MarkerKey])
    {
        self.follow_map(ui.ctx());
        if !self.has_land_to_show()
        {
            return;
        }
        let map = self.map_panel.map.clone();
        let mut opened = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                let around = map.as_ref().filter(|map| return map.model.players.iter().any(|player| return !player.is_start));
                let around = around.map(|map| return format!("Around {}", map.from_where()));
                heading(ui, Icon::Map, title.unwrap_or(around.as_deref().unwrap_or("The map")));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if labeled_button(ui, Icon::Map, "Open the map", Weight::Plain).clicked()
                    {
                        opened = Some(Opened::Map);
                    }
                });
            });
            let width = ui.available_width();
            let height = (room - AROUND_PICTURE).min(width * MOST_OF_WIDTH).max(LEAST_HEIGHT);
            let (canvas, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
            response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Open the map"));
            if !ui.is_rect_visible(canvas)
            {
                return;
            }
            let Some(map) = &map else
            {
                ui.painter().rect_filled(canvas, CornerRadius::same(theme::CONTROL_CORNER), colors(ui).sunken);
                ui.put(Rect::from_center_size(canvas.center(), vec2(32.0, 32.0)), egui::Spinner::new().size(24.0));
                return;
            };
            let markers: Vec<&MapMarker> = places.iter().filter_map(|key| return map.marker(key)).filter(|marker| return map.place(marker).is_some()).collect();
            let pointed = draw_land(ui, &mut self.map_panel, map, canvas, &response, &markers);
            if response.clicked()
            {
                opened = Some(pointed.map_or(Opened::Map, Opened::Marker));
            }
        });
        match opened
        {
            None => {}
            Some(Opened::Map) => self.tab = UiTab::Map,
            Some(Opened::Marker(key)) =>
            {
                if let Some(checklist) = &self.completion.checklist
                {
                    self.open_map_marker(map_link(checklist, &key.category, &key.item));
                }
            }
        }
    }
}

/// Draw the picture with its marks. Returns the marker under the pointer.
fn draw_land(ui: &egui::Ui, panel: &mut MapPanelState, map: &ShownMap, canvas: Rect, response: &egui::Response, markers: &[&MapMarker]) -> Option<MarkerKey>
{
    let (Some(picture), Some(size)) = (&map.picture, map.picture_size()) else
    {
        return None;
    };
    let painter = ui.painter_at(canvas);
    let look = MapLook::of(panel.dimmed, ui.visuals().dark_mode);
    let players = map.model.players.iter().filter_map(|player| return map.place_of(player.world));
    let points: Vec<Pos2> = players.take(1).chain(markers.iter().filter_map(|marker| return map.place(marker))).collect();
    let placed = map.view_around(canvas, part_around(&points), CLOSEST)?.placed(canvas, size);
    draw_open_sea(&painter, picture, look, placed, colors(ui).sunken);
    draw_tiles(&painter, panel, picture, look, placed);

    let spots: Vec<(&MapMarker, Pos2)> = markers.iter().filter_map(|marker| return Some((*marker, placed.lerp_inside(map.place(marker)?.to_vec2())))).collect();
    let mut taken: Vec<Rect> = spots.iter().map(|(_, at)| return Rect::from_center_size(*at, vec2(MARK_RADIUS * 2.0, MARK_RADIUS * 2.0))).collect();
    let saved_at = map.model.players.first().and_then(|player| return map.place_of(player.world)).map(|at| return placed.lerp_inside(at.to_vec2()));
    taken.extend(saved_at.map(|at| return Rect::from_center_size(at, vec2(PLAYER_ROOM, PLAYER_ROOM))));
    let mut names: Vec<(&str, Pos2, Align2)> = Vec::new();
    let are_few = spots.len() <= MOST_NAMES;
    for (marker, at) in spots.iter().filter(|_| return are_few)
    {
        let letters = note_size(&painter, &marker.item_name);
        if let Some((corner, anchor)) = place_of_name(canvas, *at, letters, &taken)
        {
            taken.push(anchor.anchor_size(corner, letters));
            names.push((&marker.item_name, corner, anchor));
        }
    }
    let players = PlayerMarks::lay_out(&painter, (map, panel.live.mark()), placed, &taken);
    taken.extend(players.covered());
    draw_district_names(&painter, &map.districts, placed, &Obstacles { plates: taken, ..Obstacles::default() }, look, (NameChoice::default(), NameMotion::still()));

    let pointer = response.hover_pos();
    let under = pointer.and_then(|pointer| {
        let near = spots.iter().map(|(marker, at)| return (at.distance(pointer), *marker)).filter(|(distance, _)| return *distance <= MARK_RADIUS + 4.0);
        return near.min_by(|(one, _), (other, _)| return one.total_cmp(other)).map(|(_, marker)| return marker);
    });
    let saved = players.draw(&painter, false, pointer);
    let told = players.draw(&painter, true, pointer).or(saved);
    // The nearest one is drawn last, over the others.
    for (marker, at) in spots.iter().rev()
    {
        let key = MarkerKey::of(marker);
        let is_pointed = under.is_some_and(|under| return key.is(under)) || panel.pointed.as_ref().is_some_and(|pointed| return pointed.is(marker));
        let near = ui.ctx().animate_bool(egui::Id::new(("land_mark", &marker.category, &marker.item_id)), is_pointed);
        let radius = if are_few { MARK_RADIUS } else { SMALL_MARK } + HOVER_GROWTH * near;
        painter.circle_filled(pos2(at.x, at.y + 1.5), radius + 2.0, Color32::from_black_alpha(110));
        draw_marker(&painter, map, marker, *at, radius);
        if near > 0.0
        {
            painter.circle_stroke(*at, radius + 4.0, Stroke::new(2.5_f32, Color32::WHITE.gamma_multiply(near)));
        }
    }
    players.draw_names(&painter);
    for (name, corner, anchor) in names
    {
        note(&painter, corner, anchor, name);
    }
    if let Some((at, text)) = told
    {
        note(&painter, pos2(at.x, at.y - PLAYER_ROOM / 2.0), Align2::CENTER_BOTTOM, &text);
    }
    round_the_corners(ui, canvas);

    let response = response.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(marker) = under
    {
        let words = panel.pins.note(&marker.category, &marker.item_id);
        response.on_hover_ui_at_pointer(|ui| marker_hint(ui, map, marker, words));
    }
    return under.map(MarkerKey::of);
}

/// The tiles of a picture end square; the card around it covers their corners.
fn round_the_corners(ui: &egui::Ui, canvas: Rect)
{
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    let colors = colors(ui);
    ui.painter().rect_stroke(canvas, corner, Stroke::new(5.0_f32, colors.surface), StrokeKind::Outside);
    ui.painter().rect_stroke(canvas, corner, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(600.0, 300.0) };
    const LETTERS: egui::Vec2 = vec2(90.0, 26.0);

    #[test]
    fn the_land_shown_has_every_place_and_some_ground_around_a_single_one()
    {
        let part = part_around(&[pos2(0.2, 0.3), pos2(0.6, 0.8)]).expect("two places");
        assert_eq!((part.min, part.max), (pos2(0.2, 0.3), pos2(0.6, 0.8)));
        let single = part_around(&[pos2(0.5, 0.5)]).expect("one place");
        assert!((single.width() - LEAST_PART).abs() < 1.0e-6 && single.center().distance(pos2(0.5, 0.5)) < 1.0e-6);
        assert_eq!(part_around(&[]), None);
    }

    #[test]
    fn a_name_goes_to_the_side_that_is_free_and_on_the_picture()
    {
        let side = |mark: Pos2, taken: &[Rect]| return place_of_name(CANVAS, mark, LETTERS, taken).map(|(_, anchor)| return anchor);
        assert_eq!(side(pos2(300.0, 150.0), &[]), Some(Align2::LEFT_CENTER));
        assert_eq!(side(pos2(560.0, 150.0), &[]), Some(Align2::RIGHT_CENTER), "it would be cut off on the right");
        let on_both_sides = [Rect::from_min_max(pos2(320.0, 140.0), pos2(400.0, 160.0)), Rect::from_min_max(pos2(200.0, 140.0), pos2(280.0, 160.0))];
        assert_eq!(side(pos2(300.0, 150.0), &on_both_sides), Some(Align2::CENTER_BOTTOM));
        assert_eq!(side(pos2(300.0, 150.0), &[CANVAS]), None, "no name rather than one over another");
    }
}
