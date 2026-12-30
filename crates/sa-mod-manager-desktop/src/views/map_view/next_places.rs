//! What to do next, under the categories where the panel has room left for it:
//! the nearest thing of each kind that can be done now, seen from where the
//! player saved.

use eframe::egui::{self, Pos2, pos2, vec2};
use super::MapAction;
use super::card_beside::said_beside;
use super::category_list::{shortened_line, whole_words};
use super::marker_list::{BADGE, ROW_HEIGHT, RowLook, marker_row, sort_by_distance};
use super::markers::look_of_marker;
use super::route_line::way_to;
use super::super::cards::heading;
use super::super::first_of_kind::{Turn, TurnWords, first_of_each_kind};
use super::super::hint::Explained;
use super::super::hints::map_lists as hints;
use super::super::icons::Icon;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapListing, MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::MapMarker;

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
    /// Those of the player's goals come first.
    rows: Vec<usize>,
    /// How many of the rows are of goals.
    goals: usize,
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
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return SearchWords::new(search));
        let open = map.model.markers.iter().enumerate().filter(|(_, marker)| {
            return marker.can_be_done_now() && panel.shows_with(map, marker, words.as_ref());
        });
        let mut nearest: Vec<usize> = open.map(|(index, _)| return index).collect();
        let all = nearest.len();
        nearest.retain(|index| return map.model.markers.get(*index).is_some_and(|marker| return marker.world.is_some()));
        sort_by_distance(map, &mut nearest);
        let markers = nearest.iter().filter_map(|index| return map.model.markers.get(*index));
        let firsts = first_of_each_kind(markers.map(|marker| return (marker.category.as_str(), turn_of(map, marker))));
        let is_by_kind = firsts.len() >= LEAST_ROWS;
        if is_by_kind
        {
            nearest = firsts.iter().filter_map(|first| return nearest.get(first.at).copied()).collect();
        }
        else
        {
            // Each waits for its turn here as well.
            nearest.sort_by_key(|index| return map.model.markers.get(*index).map(|marker| return turn_of(map, marker)));
        }
        let is_goal = |index: &usize| return map.model.markers.get(*index).is_some_and(|marker| return panel.goals.contains(&marker.category));
        nearest.sort_by_key(|index| return !is_goal(index));
        let goals = nearest.iter().filter(|index| return is_goal(index)).count();
        return Self { rows: nearest, goals, all, is_by_kind };
    }
}

fn turn_of(map: &ShownMap, marker: &MapMarker) -> Turn
{
    let turn = Turn::of(marker.standing.as_ref(), marker.is_needed);
    return turn.in_story(map.model.progress.story.as_ref(), [&marker.category, &marker.item_id]);
}

/// Less than this is too little for the categories with the block over them, and with
/// one line over them.
const ROOM_FOR_LIST: f32 = 560.0;
const ROOM_FOR_SHORT_LIST: f32 = 220.0;

/// The one row, where there is no room for more.
const LINE_ROOM: f32 = 42.0;

/// Where the next places stand in the list of the categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NextUp
{
    /// In the room that the categories leave free below them.
    Below,
    /// Over the categories, as they need all the room.
    Above,
    /// Over them in one line.
    InOneLine,
    Nowhere,
}

impl NextUp
{
    /// In a list of this height, for `categories` that need so much of it. All that the
    /// game has count, shown or not, so that nothing jumps while somebody types.
    pub(super) fn within(room: f32, categories: f32) -> Self
    {
        // cast: allow three rows are counted exactly
        let block = HEAD_HEIGHT + (ROW_HEIGHT + ROW_GAP) * LEAST_ROWS as f32;
        return match room
        {
            room if room - categories >= block => Self::Below,
            room if room - block >= ROOM_FOR_LIST => Self::Above,
            room if room - LINE_ROOM >= ROOM_FOR_SHORT_LIST => Self::InOneLine,
            _ => Self::Nowhere,
        };
    }
}

/// The nearest place to go to on one line, and the way to the whole list.
pub(super) fn next_in_one_line(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    // Without a place to start from nothing is near.
    if map.model.players.is_empty()
    {
        return None;
    }
    let next = NextPlaces::of(panel, map);
    let index = *next.rows.first()?;
    let marker = map.model.markers.get(index)?;
    let mut action = None;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), LINE_ROOM), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        whole_list(ui, panel, next.all);
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_ROOM), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Next up: {}", marker.item_name)));
        let inks = colors(ui);
        if response.hovered() || response.has_focus()
        {
            ui.painter().rect_filled(row, theme::CONTROL_CORNER, inks.hovered);
            panel.pointed = Some(MarkerKey::of(marker));
        }
        let middle = row.center().y;
        let mark = pos2(row.left() + 8.0 + BADGE, middle);
        look_of_marker(map, marker).paint_marker(ui.painter(), mark, BADGE, Standing::of(marker));
        let far = theme::strong_font(ui.style(), theme::SMALL_SIZE);
        let far = ui.painter().layout_no_wrap(way_to(map, marker).unwrap_or_default(), far, inks.muted);
        let (from, to) = (mark.x + BADGE + 10.0, row.right() - far.size().x - 10.0);
        // A mission and its medal have one name, and only the category tells them apart.
        let title = whole_words(ui, &["Next up", map.category_name(&marker.category)], to - from - 8.0, inks.muted);
        let name = shortened_line(ui, &marker.item_name, to - from - 8.0, inks.text);
        for (galley, at) in [(title, pos2(from, row.top() + 4.0)), (name, pos2(from, middle - 2.0))]
        {
            ui.painter().galley(at, galley, inks.text);
        }
        ui.painter().galley(pos2(to, middle - far.size().y / 2.0), far, inks.text);
        let whom = map.other_near(marker).unwrap_or(map.from_where());
        let away = way_to(map, marker).map(|way| return format!("{way} away from {whom}"));
        let goal = (next.goals > 0).then(|| return "One of your goals".to_string());
        let now = [away, goal].into_iter().flatten().collect::<Vec<String>>().join("\n");
        said_beside(&response, Some((map, marker, None)), hints::NEXT_LINE.named(&marker.item_name).now(now));
        if response.clicked()
        {
            action = Some(MapAction::GoTo(index));
        }
    });
    return action;
}

/// The button that lists everything that can be done now.
fn whole_list(ui: &mut egui::Ui, panel: &mut MapPanelState, all: usize)
{
    if ui.button(format!("All {all}")).explained(&hints::ALL_NOW).clicked()
    {
        (panel.listing, panel.nearest_first, panel.only_now) = (MapListing::Markers, true, true);
    }
}

/// The first of them, by its number in the model, and its place on the picture. A route
/// says itself where to go next.
pub(super) fn next_on_map(panel: &MapPanelState, map: &ShownMap) -> Option<(usize, Pos2)>
{
    if map.model.players.is_empty() || panel.route.is_some() || panel.calibrating
    {
        return None;
    }
    let next = *NextPlaces::of(panel, map).rows.first()?;
    return Some((next, map.place(map.model.markers.get(next)?)?));
}

/// How many rows fit into `room`; none when there are too few of them.
fn rows_that_fit(room: f32) -> usize
{
    // cast: allow a count of rows in a window is small, and never below nothing here
    let rows = ((room - HEAD_HEIGHT) / (ROW_HEIGHT + ROW_GAP)).max(0.0) as usize;
    return if rows < LEAST_ROWS { 0 } else { rows.min(MOST_ROWS) };
}

/// Draw them into the part of the scrolled list that is free below the cursor.
pub(super) fn next_below(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let most = rows_that_fit(ui.clip_rect().bottom() - ui.cursor().top());
    return next_places(ui, panel, map, (most, GAP));
}

/// Draw a few of them over the categories, with a line that parts them from those.
pub(super) fn next_above(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let top = ui.cursor().top();
    let action = next_places(ui, panel, map, (LEAST_ROWS, 2.0));
    if ui.cursor().top() > top
    {
        ui.add_space(4.0);
        ui.separator();
    }
    return action;
}

/// The heading and at `most` so many rows, with a gap above them.
fn next_places(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (most, gap): (usize, f32)) -> Option<MapAction>
{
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
    ui.add_space(gap);
    ui.horizontal(|ui| {
        heading(ui, Icon::Locate, &hints::NEXT_UP);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            whole_list(ui, panel, next.all);
        });
    });
    let from = map.from_where();
    let nearest = if next.is_by_kind { "Nearest of its kind to" } else { "Nearest to" };
    ui.label(theme::muted(ui, format!("{nearest} {from}, in a straight line"))).explained(&hints::NEXT_FROM);
    ui.add_space(2.0);
    let mut action = None;
    // The gap of these rows is not that of what comes after them.
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, ROW_GAP);
    let listed = || return next.rows.iter().take(most).filter_map(|index| return Some((*index, map.model.markers.get(*index)?)));
    let others = listed().skip(next.goals);
    let mut words = TurnWords::of(others.map(|(_, marker)| return (turn_of(map, marker), marker.standing.as_ref())));
    let mut room = most;
    for (at, (index, marker)) in listed().enumerate()
    {
        // The words between the rows take the room of one, and never stand last.
        let words = match at
        {
            0 if next.goals > 0 => Some("Your goals"),
            _ if at < next.goals => None,
            _ => words.before(turn_of(map, marker)).or((at > 0 && at == next.goals).then_some("Besides your goals")),
        };
        let taken = if words.is_some() { 2 } else { 1 };
        if room < taken
        {
            break;
        }
        room = room.saturating_sub(taken);
        if let Some(words) = words
        {
            ui.add_space(4.0);
            ui.label(theme::muted(ui, words)).explained(hints::NEXT_PART.named(words));
        }
        let distance = way_to(map, marker);
        let look = RowLook {
            is_selected: panel.selected.as_ref().is_some_and(|key| return key.is(marker)),
            is_faded: panel.pins.hiding(marker).is_some(),
            is_lit: panel.under_pointer.iter().any(|key| return key.is(marker)),
            is_news: false,
            end: distance.as_deref().map(|words| return (words, colors(ui).muted)),
            near: map.other_near(marker),
            search: panel.search.trim(),
        };
        let row = marker_row(ui, map, marker, look);
        if row.hovered()
        {
            panel.pointed = Some(MarkerKey::of(marker));
        }
        if row.clicked()
        {
            action = Some(MapAction::GoTo(index));
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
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
        map.model.players.push(PlayerPlace { name: None, world: [-40.0, -40.0], area: None, is_start: false, is_home: false, is_played: true, is_live: false });
        for marker in &mut map.model.markers
        {
            marker.state = MarkerState::Missing;
        }
        return map;
    }

    #[test]
    fn a_long_list_of_categories_has_the_next_places_over_it()
    {
        assert_eq!(NextUp::within(1000.0, 500.0), NextUp::Below);
        assert_eq!(NextUp::within(1000.0, 970.0), NextUp::Above);
        assert_eq!(NextUp::within(560.0, 970.0), NextUp::InOneLine, "the block would leave the list too little");
        assert_eq!(NextUp::within(200.0, 970.0), NextUp::Nowhere);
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
    fn what_the_whole_game_does_not_need_comes_last()
    {
        let mut map = map_with_a_player();
        for (marker, is_needed) in map.model.markers.iter_mut().zip([true, true, false])
        {
            marker.is_needed = Some(is_needed);
        }
        assert_eq!(NextPlaces::of(&MapPanelState::default(), &map).rows, [0, 1, 2], "the last of them is the nearest");
    }

    #[test]
    fn what_is_next_of_the_goals_comes_first()
    {
        let mut map = map_with_a_player();
        let mut panel = MapPanelState::default();
        panel.goals.insert("tags".to_string());
        let next = NextPlaces::of(&panel, &map);
        assert_eq!((next.rows, next.goals), (vec![0, 1, 2], 2), "the jump is nearer");
        for marker in map.model.markers.iter_mut().filter(|marker| return marker.category == "tags")
        {
            marker.state = MarkerState::Done;
        }
        let next = NextPlaces::of(&panel, &map);
        assert_eq!((next.rows, next.goals), (vec![2], 0), "nothing is left of the goal");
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
