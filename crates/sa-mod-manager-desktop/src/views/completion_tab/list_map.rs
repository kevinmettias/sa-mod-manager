//! The map beside an opened list: where the things of the list are. It stays in view
//! while the list is scrolled, and a list by distance takes it along: it shows where the
//! rows in sight are. What the pointer is on in the list has a ring on the map, and what it
//! is on there has its row lit.

use eframe::egui::{self, Color32, CornerRadius, Rangef, Rect, UiBuilder, Vec2, pos2, vec2};
use std::collections::HashSet;
use super::named_list::ITEM_COLUMN_WIDTH;
use super::super::hint::Explained;
use super::super::hints;
use super::super::map_view::land_around::Land;
use super::super::map_view::rows_in_sight::RowsInSight;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MapTextures, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;

/// How much of the plate the map takes, within these widths.
const SHARE: f32 = 0.45;
const LEAST_WIDTH: f32 = 280.0;
const MOST_WIDTH: f32 = 620.0;

/// The same of a map that has the room its list cannot use.
const MOST_SHARE: f32 = 0.62;
const MOST_WITH_SPARE: f32 = 780.0;

/// Between the list and the map.
pub(super) const GAP: f32 = 18.0;

/// A shorter list leaves room below itself, for the map to have this height.
pub(super) const LEAST_HEIGHT: f32 = 260.0;

/// How tall the map is, as a share of its width: as its places lie, but neither a strip
/// nor a tower.
const SHAPES: std::ops::RangeInclusive<f32> = 0.7..=1.15;

/// Of a map that goes along with its rows, whose places lie in another shape every time.
const LED_SHAPE: f32 = 1.5;

/// What stands above a list that was just opened, its card and its head, and what stands
/// above one without a card: the whole map is in sight below them.
const BELOW_A_CARD: f32 = 230.0;
const BELOW_A_HEAD: f32 = 90.0;

/// How far from the end of the page the map stays, where the page fades out.
const CLEAR_OF_FADE: f32 = 32.0;

/// Where a map of this shape stands in its column beside the list, with this much of the
/// page in sight, and so much above the list.
fn map_area(column: Rect, shape: f32, (seen, above): (Rangef, f32)) -> Rect
{
    let height = (seen.span() - above).min(column.width() * shape).min(column.height()).max(LEAST_HEIGHT);
    let lowest = (column.bottom() - height).max(column.top());
    let top = (seen.min + CLEAR_OF_FADE).clamp(column.top(), lowest);
    return Rect::from_min_size(pos2(column.left(), top), vec2(column.width(), height));
}

/// The shape for places that lie like this.
fn shape_for(places: Option<f32>) -> f32
{
    return places.unwrap_or(1.0).clamp(*SHAPES.start(), *SHAPES.end());
}

/// How wide the map is beside a list on a plate of this width; none where the names, the
/// widest of which takes so much, would have too little room. What stands behind a name may
/// be left out: it is mostly the district, and that is seen on the map.
fn width_beside(whole: f32, names: f32) -> Option<f32>
{
    let left = whole - GAP - names.min(ITEM_COLUMN_WIDTH);
    return (left >= LEAST_WIDTH).then(|| return (whole * SHARE).clamp(LEAST_WIDTH, MOST_WIDTH).min(left));
}

/// The width of a map that also takes what its list leaves free. `used` tells how much of a
/// room the list makes use of.
pub(super) fn with_spare_room(whole: f32, map: f32, used: impl Fn(f32) -> f32) -> f32
{
    let most = (whole * MOST_SHARE).min(MOST_WITH_SPARE);
    return (whole - GAP - used(whole - map - GAP)).min(most).max(map);
}

/// Those of the markers that a list names.
fn markers_of<'m>(map: &'m ShownMap, places: &[MarkerKey]) -> Vec<&'m MapMarker>
{
    let listed: HashSet<(&str, &str)> = places.iter().map(|key| return (key.category.as_str(), key.item.as_str())).collect();
    let is_listed = |marker: &&MapMarker| return listed.contains(&(marker.category.as_str(), marker.item_id.as_str()));
    return map.model.markers.iter().filter(is_listed).filter(|marker| return map.place(marker).is_some()).collect();
}

/// A list with places, for the map beside it.
#[derive(Clone, Copy)]
pub(super) struct ListBeside<'a>
{
    pub(super) key: &'a str,
    pub(super) places: &'a [MarkerKey],
    /// The rows that are in sight now.
    pub(super) rows: &'a RowsInSight<'a>,
    /// The one that the pointer is on.
    pub(super) pointed: Option<&'a MarkerKey>,
    /// Whether it was opened below its card.
    pub(super) has_card: bool,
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
    pub(super) fn width_beside(&self, (whole, names): (f32, f32), places: &[MarkerKey]) -> Option<f32>
    {
        let has_something = match &self.panel.map
        {
            Some(map) => map.picture.is_some() && !markers_of(map, places).is_empty(),
            None => self.panel.is_loading() && !places.is_empty(),
        };
        return width_beside(whole, names).filter(|_| return has_something);
    }

    /// Draw the map of a list in the column beside it.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, column: Rect, list: ListBeside<'_>) -> Option<MapClick>
    {
        let ListBeside { key, places, rows, pointed, has_card } = list;
        self.drawn.has_any = true;
        let panel = self.panel;
        let land = panel.map.as_ref().map(|map| return Land { panel, map, pointed, route: None, has_player: false, rows: Some(rows) });
        let markers = land.as_ref().map(|land| return markers_of(land.map, places)).unwrap_or_default();
        let places_lie = || return shape_for(land.as_ref().and_then(|land| return land.shape(&markers)));
        let shape = if rows.leads { LED_SHAPE } else { places_lie() };
        let above = if has_card { BELOW_A_CARD } else { BELOW_A_HEAD };
        let area = map_area(column, shape, (ui.clip_rect().y_range(), above));
        let mut ui = ui.new_child(UiBuilder::new().id_salt(("list_map", key)).max_rect(area));
        let response = ui.interact(area, ui.id().with("map"), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Open the map"));
        if !ui.is_rect_visible(area)
        {
            return None;
        }
        let Some(land) = land else
        {
            ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), colors(&ui).sunken);
            ui.put(Rect::from_center_size(area.center(), Vec2::splat(32.0)), egui::Spinner::new().size(24.0).color(Color32::GRAY));
            response.explained(hints::completion::LIST_MAP.now("The map is still being read"));
            return None;
        };
        if !std::mem::replace(&mut self.is_begun, true)
        {
            land.begin(&ui, self.textures);
        }
        let under = land.draw(&ui, self.textures, area, &response, &markers);
        if under.is_some()
        {
            self.drawn.pointed.clone_from(&under);
        }
        let is_clicked = response.clicked();
        // Over a place there is the card of what is there.
        if under.is_none()
        {
            response.explained(&hints::completion::LIST_MAP);
        }
        return is_clicked.then(|| return under.map_or(MapClick::Ground, MapClick::Place));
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
        let long = ITEM_COLUMN_WIDTH + 50.0;
        assert_eq!(width_beside(600.0, long), None);
        assert_eq!(width_beside(1000.0, long), Some(450.0));
        assert_eq!(width_beside(2400.0, long), Some(MOST_WIDTH));
        assert_eq!(width_beside(ITEM_COLUMN_WIDTH + GAP + LEAST_WIDTH, long), Some(LEAST_WIDTH), "the narrowest plate with a map");
        assert_eq!(width_beside(600.0, 200.0), Some(LEAST_WIDTH), "short names leave it more room");
        assert_eq!(width_beside(490.0, 200.0), None);
    }

    #[test]
    fn a_map_takes_what_its_list_leaves_free()
    {
        let map = |used: f32| return with_spare_room(1000.0, 450.0, |room| return used.min(room));
        assert_eq!(map(600.0), 450.0, "the list needs all it has");
        assert_eq!(map(440.0), 542.0);
        assert_eq!(map(200.0), 620.0, "a few short names are not left at the edge of a map");
        assert_eq!(with_spare_room(2000.0, 620.0, |_| return 300.0), MOST_WITH_SPARE);
    }

    #[test]
    fn the_map_stays_in_sight_while_its_list_goes_by()
    {
        let seen = Rangef::new(100.0, 800.0);
        let column = |top: f32, height: f32| return Rect::from_min_size(pos2(500.0, top), vec2(450.0, height));
        let map_area = |column: Rect, seen: Rangef| return map_area(column, shape_for(Some(2.0)), (seen, BELOW_A_CARD));
        let opened = map_area(column(300.0, 2000.0), seen);
        assert_eq!((opened.top(), opened.height()), (300.0, 470.0), "beside the first of the items");
        assert!(opened.bottom() <= seen.max, "and all of it in sight");
        assert_eq!(map_area(column(-600.0, 2000.0), seen).top(), 132.0, "scrolled down, it stays at the top of the page");
        assert_eq!(map_area(column(-1700.0, 2000.0), seen).bottom(), 300.0, "and leaves with the end of the list");
        assert_eq!(map_area(column(300.0, 60.0), seen).height(), LEAST_HEIGHT, "a short list has a map as well");
    }

    #[test]
    fn a_map_is_no_taller_than_its_places_need()
    {
        let column = Rect::from_min_size(pos2(500.0, 300.0), vec2(450.0, 2000.0));
        let height = |shape: f32| return map_area(column, shape_for(Some(shape)), (Rangef::new(100.0, 1200.0), BELOW_A_CARD)).height();
        assert_eq!([height(0.2), height(0.8), height(3.0)], [315.0, 360.0, 517.5]);
    }
}
