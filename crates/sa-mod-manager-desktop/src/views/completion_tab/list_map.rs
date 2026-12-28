//! The map beside an opened list: where the things of the list are. It stays in view
//! while the list is scrolled. What the pointer is on in the list has a ring on the map,
//! and what it is on there has its row lit.

use eframe::egui::{self, Color32, CornerRadius, Rangef, Rect, UiBuilder, Vec2, pos2, vec2};
use std::collections::HashSet;
use super::ITEM_COLUMN_WIDTH;
use super::super::map_view::land_around::Land;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MapTextures, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;

/// How much of the plate the map takes, within these widths.
const SHARE: f32 = 0.45;
const LEAST_WIDTH: f32 = 300.0;
const MOST_WIDTH: f32 = 620.0;

/// Between the list and the map.
pub(super) const GAP: f32 = 18.0;

/// A shorter list leaves room below itself, for the map to have this height.
pub(super) const LEAST_HEIGHT: f32 = 260.0;

/// Taller than this share of its width the picture shows more sea than places.
const MOST_OF_WIDTH: f32 = 1.15;

/// What stands above a list that was just opened, its card and its head: the whole map is
/// in sight below them.
const ABOVE_THE_LIST: f32 = 230.0;

/// How far from the end of the page the map stays, where the page fades out.
const CLEAR_OF_FADE: f32 = 32.0;

/// Where the map stands in its column beside the list, with this much of the page in sight.
fn map_area(column: Rect, seen: Rangef) -> Rect
{
    let height = (seen.span() - ABOVE_THE_LIST).min(column.width() * MOST_OF_WIDTH).min(column.height()).max(LEAST_HEIGHT);
    let lowest = (column.bottom() - height).max(column.top());
    let top = (seen.min + CLEAR_OF_FADE).clamp(column.top(), lowest);
    return Rect::from_min_size(pos2(column.left(), top), vec2(column.width(), height));
}

/// How wide the map is beside a list on a plate of this width; none where the names would
/// have too little room.
fn width_beside(whole: f32) -> Option<f32>
{
    let width = (whole * SHARE).clamp(LEAST_WIDTH, MOST_WIDTH);
    return (whole - width - GAP >= ITEM_COLUMN_WIDTH).then_some(width);
}

/// Those of the markers that a list names.
fn markers_of<'m>(map: &'m ShownMap, places: &[MarkerKey]) -> Vec<&'m MapMarker>
{
    let listed: HashSet<(&str, &str)> = places.iter().map(|key| return (key.category.as_str(), key.item.as_str())).collect();
    let is_listed = |marker: &&MapMarker| return listed.contains(&(marker.category.as_str(), marker.item_id.as_str()));
    return map.model.markers.iter().filter(is_listed).filter(|marker| return map.place(marker).is_some()).collect();
}

/// What a click on the map was on.
pub(super) enum MapClick
{
    Ground,
    Place(MarkerKey),
}

/// The maps beside the lists that one frame draws.
pub(super) struct ListMaps<'a>
{
    panel: &'a MapPanelState,
    textures: &'a mut MapTextures,
    is_begun: bool,
    pub(super) drawn: DrawnMaps,
}

/// What came of them.
#[derive(Default)]
pub(super) struct DrawnMaps
{
    pub(super) has_any: bool,
    /// The place that the pointer is on.
    pub(super) pointed: Option<MarkerKey>,
}

impl<'a> ListMaps<'a>
{
    pub(super) fn new(panel: &'a MapPanelState, textures: &'a mut MapTextures) -> Self
    {
        return Self { panel, textures, is_begun: false, drawn: DrawnMaps::default() };
    }

    /// How wide the map beside this list is; none where there is no room, no picture or
    /// nothing to mark on it.
    pub(super) fn width_beside(&self, whole: f32, places: &[MarkerKey]) -> Option<f32>
    {
        let has_something = match &self.panel.map
        {
            Some(map) => map.picture.is_some() && !markers_of(map, places).is_empty(),
            None => self.panel.is_loading() && !places.is_empty(),
        };
        return width_beside(whole).filter(|_| return has_something);
    }

    /// Draw the map of a list in the column beside it.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, column: Rect, (list, places): (&str, &[MarkerKey]), pointed: Option<&MarkerKey>) -> Option<MapClick>
    {
        self.drawn.has_any = true;
        let area = map_area(column, ui.clip_rect().y_range());
        let mut ui = ui.new_child(UiBuilder::new().id_salt(("list_map", list)).max_rect(area));
        let response = ui.interact(area, ui.id().with("map"), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Open the map"));
        if !ui.is_rect_visible(area)
        {
            return None;
        }
        let panel = self.panel;
        let Some(map) = &panel.map else
        {
            ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), colors(&ui).sunken);
            ui.put(Rect::from_center_size(area.center(), Vec2::splat(32.0)), egui::Spinner::new().size(24.0).color(Color32::GRAY));
            return None;
        };
        let land = Land { panel, map, pointed, route: None, has_player: false };
        if !std::mem::replace(&mut self.is_begun, true)
        {
            land.begin(&ui, self.textures);
        }
        let under = land.draw(&ui, self.textures, area, &response, &markers_of(map, places));
        if under.is_some()
        {
            self.drawn.pointed.clone_from(&under);
        }
        return response.clicked().then(|| return under.map_or(MapClick::Ground, MapClick::Place));
    }

    pub(super) fn finish(self) -> DrawnMaps
    {
        if self.is_begun
        {
            self.textures.finish();
        }
        return self.drawn;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_map_stands_beside_a_list_where_the_names_have_room_as_well()
    {
        assert_eq!(width_beside(600.0), None);
        assert_eq!(width_beside(1000.0), Some(450.0));
        assert_eq!(width_beside(2400.0), Some(MOST_WIDTH));
        assert_eq!(width_beside(ITEM_COLUMN_WIDTH + GAP + LEAST_WIDTH), Some(LEAST_WIDTH), "the narrowest plate with a map");
    }

    #[test]
    fn the_map_stays_in_sight_while_its_list_goes_by()
    {
        let seen = Rangef::new(100.0, 800.0);
        let column = |top: f32, height: f32| return Rect::from_min_size(pos2(500.0, top), vec2(450.0, height));
        let opened = map_area(column(300.0, 2000.0), seen);
        assert_eq!((opened.top(), opened.height()), (300.0, 470.0), "beside the first of the items");
        assert!(opened.bottom() <= seen.max, "and all of it in sight");
        assert_eq!(map_area(column(-600.0, 2000.0), seen).top(), 132.0, "scrolled down, it stays at the top of the page");
        assert_eq!(map_area(column(-1700.0, 2000.0), seen).bottom(), 300.0, "and leaves with the end of the list");
        assert_eq!(map_area(column(300.0, 60.0), seen).height(), LEAST_HEIGHT, "a short list has a map as well");
    }
}
