//! What else can be done close to the item of a card: a line of tiles, one for the nearest
//! of each kind, with how many there are where there are more.
//! A click goes on to one of them, and the one under the pointer is ringed on the map.

use eframe::egui::{self, CornerRadius, Stroke, StrokeKind, pos2, vec2};
use std::collections::HashSet;
use super::super::MapAction;
use super::super::markers::{draw_count, look_of_marker};
use super::super::super::compact_text::distance_in_words;
use super::super::super::hint::Explained;
use super::super::super::hints::marker_card as hints;
use super::super::super::super::theme::colors;
use super::super::super::super::window::{MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::route::distance;

/// So many tiles stand in one line of the card.
const MOST: usize = 7;

/// How far away something is still close, as a share of the longer side of the picture.
const REACH: f32 = 0.07;

pub(super) const TILE_SIDE: f32 = 26.0;
const TILE_GAP: f32 = 7.0;

/// The nearest of one kind of thing to do close to an item.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Near
{
    /// Its place in the model's list.
    pub(super) index: usize,
    /// How far away it is, in the units of the game.
    pub(super) away: f64,
    /// How many of the kind are close, with this one.
    pub(super) count: usize,
}

/// What can be done now around `marker` and is shown on the map, by what it is and who
/// gives it: of each place one item, and nothing at its own place, which the card tells
/// of anyway.
pub(in super::super) fn near_to(panel: &MapPanelState, map: &ShownMap, marker: &MapMarker) -> Vec<Near>
{
    let Some(((world, at), size)) = marker.world.zip(map.place(marker)).zip(map.picture_size()) else
    {
        return Vec::new();
    };
    let reach = size.max_elem() * REACH;
    let is_close = |other: &MapMarker| {
        return map.place(other).is_some_and(|other| return vec2((other.x - at.x) * size.x, (other.y - at.y) * size.y).length() <= reach);
    };
    let is_wanted = |other: &MapMarker| {
        return other.is_open() && other.can_be_done_now() && panel.shows(map, other) && panel.pins.hiding(other).is_none();
    };
    let mut near: Vec<(Near, [u64; 2])> = map
        .model
        .markers
        .iter()
        .enumerate()
        .filter(|(_, other)| return is_wanted(other) && is_close(other))
        .filter_map(|(index, other)| {
            let place = other.world?;
            let key = place.map(f64::to_bits);
            return (key != world.map(f64::to_bits)).then(|| return (Near { index, away: distance(world, place), count: 1 }, key));
        })
        .collect();
    near.sort_by(|(one, _), (other, _)| return one.away.total_cmp(&other.away));
    let mut told = HashSet::new();
    let mut kinds: Vec<(Near, (&str, Option<&str>))> = Vec::new();
    for (near, _) in near.into_iter().filter(|(_, place)| return told.insert(*place))
    {
        let Some(other) = map.model.markers.get(near.index) else
        {
            continue;
        };
        let kind = (other.category.as_str(), other.person.as_deref());
        match kinds.iter_mut().find(|(_, known)| return *known == kind)
        {
            Some((nearest, _)) => nearest.count = nearest.count.saturating_add(1),
            None => kinds.push((near, kind)),
        }
    }
    return kinds.into_iter().map(|(near, _)| return near).take(MOST).collect();
}

/// The tiles of what is near.
pub(super) fn near_tiles(ui: &mut egui::Ui, map: &ShownMap, near: &[Near]) -> Option<MapAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = TILE_GAP;
        for Near { index, away, count } in near
        {
            let Some(marker) = map.model.markers.get(*index) else
            {
                continue;
            };
            let tile = look_of_marker(map, marker).tile(ui, TILE_SIDE);
            let tile = ui.interact(tile.rect, ui.id().with(("near", index)), egui::Sense::click());
            tile.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &marker.item_name));
            if *count > 1
            {
                draw_count(ui.painter(), pos2(tile.rect.right() - 1.0, tile.rect.top() + 2.0), *count);
            }
            if tile.hovered() || tile.has_focus()
            {
                let edge = Stroke::new(2.0_f32, colors(ui).accent);
                ui.painter().rect_stroke(tile.rect.expand(1.0), CornerRadius::same(7), edge, StrokeKind::Outside);
                action = Some(MapAction::PointAt(MarkerKey::of(marker)));
            }
            if tile.clicked()
            {
                action = Some(MapAction::Select(*index));
            }
            let far = distance_in_words(*away, map.model.layout.routes.is_in_metres).map(|far| return format!(", {far} from here")).unwrap_or_default();
            let more = count.checked_sub(1).filter(|more| return *more > 0).map(|more| return format!("\nand {more} more around here"));
            let now = format!("{}{far}{}", map.category_name(&marker.category), more.unwrap_or_default());
            tile.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::NEAR_TILE.named(&marker.item_name).now(now));
        }
    });
    return action;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::super::window::sample_map;
    use crate::capabilities::world_map::MarkerState;

    #[test]
    fn what_is_left_around_a_place_is_told_with_the_nearest_first()
    {
        let mut map = sample_map();
        for marker in &mut map.model.markers
        {
            (marker.state, marker.standing) = (MarkerState::Missing, None);
        }
        let mut panel = MapPanelState::default();
        let first = map.model.markers.first().expect("a marker").clone();
        let all = near_to(&panel, &map, &first);
        let name = |near: &Near| return map.model.markers.get(near.index).map(|marker| return marker.item_id.clone());
        assert!(all.iter().all(|near| return name(near).as_ref() != Some(&first.item_id)), "the item itself is not near to itself: {all:?}");
        assert!(all.is_sorted_by(|one, other| return one.away <= other.away), "{all:?}");
        let mut placeless = first.clone();
        placeless.world = None;
        assert_eq!(near_to(&panel, &map, &placeless), []);
        // Only what the map shows.
        for marker in &map.model.markers
        {
            panel.hidden_categories.insert(marker.category.clone());
        }
        assert_eq!(near_to(&panel, &map, &first), []);
    }

    #[test]
    fn of_several_things_of_one_kind_the_nearest_is_told_with_their_number_and_nothing_far_away()
    {
        let mut map = sample_map();
        let first = map.model.markers.first().expect("a marker").clone();
        let [x, y] = first.world.expect("it has a place");
        let at = |id: &str, world: [f64; 2]| {
            let mut other = first.clone();
            (other.item_id, other.world, other.state, other.standing) = (id.to_string(), Some(world), MarkerState::Missing, None);
            return other;
        };
        let mut done = at("done", [x + 1.0, y]);
        done.state = MarkerState::Done;
        let mut from_another = at("from another", [x + 4.0, y]);
        from_another.person = Some("Somebody else".to_string());
        let (beside, at_the_same_place) = (at("beside", [x + 3.0, y]), at("same place", [x + 3.0, y]));
        map.model.markers = vec![at("far", [x + 1.0e9, y]), beside, at_the_same_place, at("next", [x, y + 2.0]), done, from_another];
        let near = near_to(&MapPanelState::default(), &map, &first);
        assert_eq!(near, [Near { index: 3, away: 2.0, count: 2 }, Near { index: 5, away: 4.0, count: 1 }]);
    }
}
