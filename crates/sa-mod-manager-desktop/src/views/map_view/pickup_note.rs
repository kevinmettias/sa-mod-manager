//! What the player picked up a moment ago, while the game runs: a slim note in the corner in
//! place of the whole card of the changes, which would lie over the map after every single
//! thing. It says what it was, how far its kind is, and where the next one of it is.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::MapAction;
use super::changes_card::over_corner;
use super::markers::look_of_marker;
use super::route_line::way_to;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::motion::{GROWING, appearing, gliding};
use super::super::page_parts::thousands;
use super::super::progress_marks::{paint_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapChanges, ShownMap};
use crate::capabilities::world_map::MapMarker;

const TILE: f32 = 30.0;
const BAR: f32 = 4.0;
const ARROW: f32 = 6.5;

/// What the user does with the note.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) enum NoteClick
{
    /// See everything that changed.
    Unfold,
    Close,
}

/// Draw it over the corner of the map. Returns where it ends to the right, what was done with
/// it, and where to go.
pub(super) fn pickup_note(ui: &egui::Ui, canvas: Rect, map: &ShownMap, changes: &MapChanges) -> (f32, Option<NoteClick>, Option<MapAction>)
{
    let mut clicked = (None, None);
    let right = over_corner(ui, canvas, |ui| clicked = note_lines(ui, map, changes, true));
    let (click, next) = clicked;
    return (right, click, next.map(MapAction::GoTo));
}

/// What the note says, on whatever it lies. Returns what was done with it, and the marker that
/// was clicked. Only where there is room for the whole card it can be unfolded.
pub(in super::super) fn note_lines(ui: &mut egui::Ui, map: &ShownMap, changes: &MapChanges, can_unfold: bool) -> (Option<NoteClick>, Option<usize>)
{
    let latest = changes.latest(map);
    let Some(marker) = latest.first().and_then(|index| return map.model.markers.get(*index)) else
    {
        return (None, None);
    };
    let mut click = None;
    let coming = appearing(ui.ctx(), egui::Id::new("map_pickup"), &latest);
    ui.set_opacity(coming);
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    ui.horizontal(|ui| {
        let (tile, sign) = ui.allocate_exact_size(Vec2::splat(TILE), egui::Sense::hover());
        look_of_marker(map, marker).paint_tile(ui.painter(), tile);
        tick_on(ui.painter(), tile, (coming, colors(ui).done));
        sign.explained(&hints::map::PICKED_UP);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, &hints::map::CLOSE_NEWS).clicked()
            {
                click = Some(NoteClick::Close);
            }
            if can_unfold && icon_button(ui, Icon::ChevronDown, &hints::map::UNFOLD_NEWS).clicked()
            {
                click = Some(NoteClick::Unfold);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let more = latest.len().saturating_sub(1);
                let name = if more > 0 { format!("{} and {more} more", marker.item_name) } else { marker.item_name.clone() };
                ui.add(egui::Label::new(theme::strong(ui, name.as_str(), theme::BODY_SIZE)).truncate()).explained(hints::map::PICKED_UP.named(name));
                ui.add(egui::Label::new(theme::muted(ui, standing(map, marker))).truncate()).explained(&hints::map::PICKED_UP);
            });
        });
    });
    if let Some((done, total)) = counted(map, marker)
    {
        // The bar grows from where it was, as this one counts now.
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR), egui::Sense::hover());
        let id = egui::Id::new(("map_pickup_share", marker.category.as_str()));
        let share = gliding(ui.ctx(), id, share_of(done, total), GROWING);
        paint_bar(ui.painter(), bar, share, [colors(ui).done, colors(ui).line]);
    }
    let next = nearest_left(map, &marker.category).filter(|index| return next_line(ui, map, *index));
    return (click, next);
}

/// `CDs: 29 of 50, 3 not saved yet`.
fn standing(map: &ShownMap, marker: &MapMarker) -> String
{
    let kind = map.category_name(&marker.category);
    let counted = counted(map, marker).map_or_else(|| return kind.to_string(), |(done, total)| return format!("{kind}: {} of {}", thousands(done), thousands(total)));
    return match map.model.beside_save.map_or(0, |beside| return beside.not_saved)
    {
        0 => counted,
        not_saved => format!("{counted}, {} not saved yet", thousands(not_saved)),
    };
}

/// How much of its kind is done.
fn counted(map: &ShownMap, marker: &MapMarker) -> Option<(usize, usize)>
{
    let category = map.model.progress.categories.iter().find(|category| return category.id == marker.category)?;
    return (category.total > 0).then_some((category.done, category.total));
}

/// The nearest marker of a kind that can be done now, from where the player is.
fn nearest_left(map: &ShownMap, category: &str) -> Option<usize>
{
    let player = map.model.players.iter().find(|player| return player.is_live).or(map.model.players.first())?.world;
    let away = |world: [f64; 2]| {
        let [across, down] = [world[0] - player[0], world[1] - player[1]];
        return across.hypot(down);
    };
    let left = map.model.markers.iter().enumerate().filter(|(_, marker)| return marker.category == category && marker.can_be_done_now());
    return left.filter_map(|(index, marker)| return Some((index, away(marker.world?)))).min_by(|one, other| return one.1.total_cmp(&other.1)).map(|(index, _)| return index);
}

/// `Next  Hidden CD 12  180 m`, with an arrow that points there on the map.
/// Returns whether it was clicked.
fn next_line(ui: &mut egui::Ui, map: &ShownMap, index: usize) -> bool
{
    let Some(marker) = map.model.markers.get(index) else
    {
        return false;
    };
    let way = way_to(map, marker).unwrap_or_default();
    let from = map.model.players.first().and_then(|player| return map.place_of(player.world));
    let turn = from.zip(map.place(marker)).map(|(from, to)| return (to.y - from.y).atan2(to.x - from.x));
    let row = ui.horizontal(|ui| {
        let (sign, _) = ui.allocate_exact_size(Vec2::splat(TILE * 0.6), egui::Sense::hover());
        let ink = theme::ink(ui, colors(ui).accent);
        match turn
        {
            Some(turn) => paint_arrow(ui.painter(), sign.center(), turn, ink),
            None => Icon::Locate.paint(ui.painter(), sign.center(), 14.0, ink),
        }
        ui.label(theme::muted(ui, "Next"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(theme::strong(ui, way.as_str(), theme::SMALL_SIZE));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(marker.item_name.as_str()).size(theme::SMALL_SIZE)).truncate());
            });
        });
    });
    let response = ui.interact(row.response.rect, ui.id().with("map_pickup_next"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Next: {}", marker.item_name)));
    let is_clicked = response.clicked();
    response.explained(hints::map::PICKUP_NEXT.named(marker.item_name.as_str()).now(way));
    return is_clicked;
}

/// A small green tick on the corner of a tile. It grows in.
fn tick_on(painter: &egui::Painter, tile: Rect, (grown, green): (f32, Color32))
{
    let (at, radius) = (pos2(tile.right() - 3.0, tile.bottom() - 3.0), 7.5 * grown);
    painter.circle(at, radius, green, Stroke::new(1.5_f32, Color32::WHITE));
    if radius > 4.0
    {
        Icon::Check.paint(painter, at, radius * 1.4, Color32::WHITE);
    }
}

/// An arrow head that points this way: 0 is to the right, and it turns with the clock.
fn paint_arrow(painter: &egui::Painter, middle: Pos2, turn: f32, ink: Color32)
{
    let (sine, cosine) = turn.sin_cos();
    let corners = [[1.0_f32, 0.0_f32], [-0.8, 0.75], [-0.35, 0.0], [-0.8, -0.75]];
    let points = corners.map(|[x, y]| return pos2(middle.x + (x * cosine - y * sine) * ARROW, middle.y + (x * sine + y * cosine) * ARROW));
    let [tip, left, notch, right] = points;
    painter.add(Shape::convex_polygon(vec![tip, left, notch], ink, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![tip, notch, right], ink, Stroke::NONE));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use crate::capabilities::world_map::{MarkerState, PlayerPlace};

    #[test]
    fn the_nearest_one_that_is_left_comes_next()
    {
        let mut map = sample_map();
        let tags: Vec<usize> = map.model.markers.iter().enumerate().filter(|(_, marker)| return marker.category == "tags" && marker.world.is_some()).map(|(index, _)| return index).collect();
        let [near, far, ..] = tags.as_slice() else { panic!("the sample has two tags with a place") };
        let world = map.model.markers.get(*near).and_then(|marker| return marker.world).expect("a place");
        map.model.players = vec![PlayerPlace { name: None, world, area: None, is_start: false, is_home: false, is_played: true, is_live: true }];
        for index in &tags
        {
            map.model.markers.get_mut(*index).expect("a tag").state = MarkerState::Missing;
        }
        assert_eq!(nearest_left(&map, "tags"), Some(*near));
        map.model.markers.get_mut(*near).expect("a tag").state = MarkerState::Done;
        assert_ne!(nearest_left(&map, "tags"), Some(*near), "what was just picked up is not next");
        assert!(nearest_left(&map, "tags").is_some_and(|next| return tags.contains(&next)), "{far}");
        map.model.players.clear();
        assert_eq!(nearest_left(&map, "tags"), None);
    }
}
