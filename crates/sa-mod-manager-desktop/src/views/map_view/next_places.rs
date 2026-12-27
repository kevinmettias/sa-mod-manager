//! What to do next, under the categories where the panel has room left for it:
//! the nearest thing of each kind that can be done now, seen from where the
//! player saved.

use eframe::egui;
use super::MapAction;
use super::marker_list::{ROW_HEIGHT, RowLook, marker_row, sort_by_distance};
use super::route_line::way_to;
use super::super::cards::heading;
use super::super::first_of_kind::{first_of_each_kind, is_within_reach};
use super::super::icons::Icon;
use super::super::super::theme;
use super::super::super::window::{MapListing, MapPanelState, MarkerKey, ShownMap};

/// The gap above the heading.
const GAP: f32 = 18.0;

/// The room of the heading and the line under it, with the gap above and what
/// is left free below the rows.
const HEAD_HEIGHT: f32 = GAP + 70.0;

const ROW_GAP: f32 = 1.0;

/// Fewer rows than this say too little for the room they take.
const LEAST_ROWS: usize = 3;
const MOST_ROWS: usize = 10;

/// The places to go to next, by their number in the model.
struct NextPlaces
{
    rows: Vec<usize>,
    /// How much can be done now, listed here or not, and with a place or
    /// without: what the whole list then shows.
    all: usize,
    /// One of each kind, and not simply the nearest.
    is_by_kind: bool,
}

impl NextPlaces
{
    /// From what the filters let through. With few kinds among it the nearest
    /// places follow each other, whatever kind they are.
    fn of(panel: &MapPanelState, map: &ShownMap) -> Self
    {
        let open = map.model.markers.iter().enumerate().filter(|(_, marker)| {
            return marker.can_be_done_now() && panel.shows(map, marker);
        });
        let mut nearest: Vec<usize> = open.map(|(index, _)| return index).collect();
        let all = nearest.len();
        nearest.retain(|index| return map.model.markers.get(*index).is_some_and(|marker| return marker.world.is_some()));
        sort_by_distance(map, &mut nearest);
        let markers = nearest.iter().filter_map(|index| return map.model.markers.get(*index));
        let firsts = first_of_each_kind(markers.map(|marker| return (marker.category.as_str(), marker.standing.as_ref())));
        let is_by_kind = firsts.len() >= LEAST_ROWS;
        if is_by_kind
        {
            nearest = firsts.iter().filter_map(|first| return nearest.get(first.at).copied()).collect();
        }
        else
        {
            // What needs more money or skill comes after the rest here as well.
            nearest.sort_by_key(|index| {
                return !map.model.markers.get(*index).is_some_and(|marker| return is_within_reach(marker.standing.as_ref()));
            });
        }
        return Self { rows: nearest, all, is_by_kind };
    }
}

/// How many rows fit into `room`; none when there are too few of them.
fn rows_that_fit(room: f32) -> usize
{
    // cast: allow a count of rows in a window is small, and never below nothing here
    let rows = ((room - HEAD_HEIGHT) / (ROW_HEIGHT + ROW_GAP)).max(0.0) as usize;
    return if rows < LEAST_ROWS { 0 } else { rows.min(MOST_ROWS) };
}

/// Draw them into the part of the scrolled list that is free below the cursor.
pub(super) fn next_places(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let most = rows_that_fit(ui.clip_rect().bottom() - ui.cursor().top());
    // Without a place to start from nothing is near.
    if most == 0 || map.model.players.is_empty()
    {
        return None;
    }
    let next = NextPlaces::of(panel, map);
    if next.rows.is_empty()
    {
        return None;
    }
    ui.add_space(GAP);
    ui.horizontal(|ui| {
        heading(ui, Icon::Locate, "Next up");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let whole_list = ui.button(format!("All {}", next.all)).on_hover_text("List everything that can be done now by its distance");
            if whole_list.clicked()
            {
                (panel.listing, panel.nearest_first, panel.only_now) = (MapListing::Markers, true, true);
            }
        });
    });
    let is_start = map.model.players.iter().all(|player| return player.is_start);
    let from = if is_start { "where the game goes on" } else { "where you saved" };
    let nearest = if next.is_by_kind { "Nearest of its kind to" } else { "Nearest to" };
    ui.label(theme::muted(ui, format!("{nearest} {from}")));
    ui.add_space(2.0);
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    let mut action = None;
    for index in next.rows.iter().take(most)
    {
        let Some(marker) = map.model.markers.get(*index) else
        {
            continue;
        };
        let distance = way_to(map, marker);
        let look = RowLook {
            is_selected: panel.selected.as_ref().is_some_and(|key| return key.is(marker)),
            is_faded: panel.pins.hiding(marker).is_some(),
            distance: distance.as_deref(),
        };
        let row = marker_row(ui, map, marker, look);
        if row.hovered()
        {
            panel.pointed = Some(MarkerKey::of(marker));
        }
        if row.clicked()
        {
            action = Some(MapAction::GoTo(*index));
        }
    }
    return action;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use super::super::super::first_of_kind::tests::too_hard;
    use crate::capabilities::world_map::{MarkerState, PlayerPlace};

    fn map_with_a_player() -> ShownMap
    {
        let mut map = sample_map();
        map.model.players.push(PlayerPlace { name: None, world: [-40.0, -40.0], area: None, is_start: false, is_home: false, is_played: true });
        for marker in &mut map.model.markers
        {
            marker.state = MarkerState::Missing;
        }
        return map;
    }

    #[test]
    fn with_few_kinds_the_nearest_places_follow_each_other()
    {
        let next = NextPlaces::of(&MapPanelState::default(), &map_with_a_player());
        assert!(!next.is_by_kind);
        // The last of the sample can be done as well, and lies nowhere.
        assert_eq!((next.rows, next.all), (vec![2, 0, 1], 4));
    }

    #[test]
    fn with_enough_kinds_each_is_named_once()
    {
        let mut map = map_with_a_player();
        for (marker, category) in map.model.markers.iter_mut().zip(["tags", "races", "jumps", "jumps"])
        {
            marker.category = category.to_string();
        }
        // The last of the sample has no place; nearer than the first jump it takes its row.
        map.model.markers.last_mut().expect("the sample has markers").world = Some([-45.0, -45.0]);
        let next = NextPlaces::of(&MapPanelState::default(), &map);
        assert!(next.is_by_kind);
        assert_eq!((next.rows, next.all), (vec![3, 0, 1], 4));
    }

    #[test]
    fn what_needs_more_skill_comes_after_what_does_not()
    {
        let mut map = map_with_a_player();
        // The nearest of the sample.
        map.model.markers.get_mut(2).expect("the sample has it").standing = Some(too_hard());
        assert_eq!(NextPlaces::of(&MapPanelState::default(), &map).rows, [0, 1, 2]);
    }

    #[test]
    fn a_hidden_category_is_not_next()
    {
        let mut panel = MapPanelState::default();
        panel.hidden_categories.insert("jumps".to_string());
        assert_eq!(NextPlaces::of(&panel, &map_with_a_player()).rows, [0, 1]);
    }

    #[test]
    fn too_little_room_gets_no_rows()
    {
        assert_eq!(rows_that_fit(-40.0), 0);
        assert_eq!(rows_that_fit(HEAD_HEIGHT + 2.0 * ROW_HEIGHT), 0);
        assert_eq!(rows_that_fit(HEAD_HEIGHT + 3.2 * (ROW_HEIGHT + ROW_GAP)), 3);
        assert_eq!(rows_that_fit(4000.0), MOST_ROWS);
    }
}
