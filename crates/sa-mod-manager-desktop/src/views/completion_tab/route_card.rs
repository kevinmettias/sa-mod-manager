//! The planned route, above what to do next: the stops ahead with how far each is along
//! the way, and the buttons that go on, go back and end it. The map leads along the same.

use eframe::egui::{self, Align2, CornerRadius, Rect, pos2, vec2};
use super::ChecklistAction;
use super::item_row::{ItemRow, TILE_SIDE, facts_of_item, sign_of_item, small_font};
use super::sections::When;
use super::super::cards::{card, heading};
use super::super::compact_text::{Piece, distance_in_words};
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, hint_below, title_of_card};
use super::super::map_view::stop_list::{RouteTime, rough_time, time_choice};
use super::super::map_view::venue_list::to_buy;
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::map_view::route_line::{LINE_COLOR, NUMBER_COLOR, way_in_brief};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ManagerWindow, MapPanelState, MapRoute, MarkerKey, ShownMap, StopOnWay, StopStanding};
use crate::capabilities::world_map::MapMarker;

/// How many of the stops ahead are listed.
const STOPS: usize = 4;

const NUMBER_SIDE: f32 = 15.0;
const NUMBER_SIZE: f32 = 10.0;

/// The route that is planned on the map.
#[derive(Clone, Copy)]
pub(super) struct PlannedWay<'a>
{
    pub(super) map: &'a ShownMap,
    pub(super) route: &'a MapRoute,
    time: RouteTime,
}

/// A stop that is left, with the number the map gives it.
struct StopAhead<'r>
{
    number: usize,
    on_way: StopOnWay<'r>,
}

impl<'a> PlannedWay<'a>
{
    /// Nothing while no route is planned.
    pub(super) fn of(panel: &'a MapPanelState) -> Option<Self>
    {
        return Some(Self { map: panel.map.as_deref()?, route: panel.route.as_ref()?, time: RouteTime::of(panel) });
    }

    fn stops_ahead(&self) -> Vec<StopAhead<'_>>
    {
        let stops = self.route.on_the_way().into_iter().enumerate();
        let ahead = stops.filter(|(_, stop)| return matches!(stop.standing, StopStanding::Next | StopStanding::Ahead));
        return ahead.map(|(index, on_way)| return StopAhead { number: index.saturating_add(1), on_way }).collect();
    }

    /// The rows that its card takes from a list below it, with the one of its heading.
    pub(super) fn rows(&self) -> usize
    {
        return self.route.way_ahead().take(STOPS).count().saturating_add(1);
    }

    /// `15 stops, about 30 min: 9.2 km, 8 min driving`.
    fn in_words(&self, left: usize) -> String
    {
        let stops = match left
        {
            0 => return "Nothing on it is missing in this save any more.".to_string(),
            1 => "1 stop".to_string(),
            _ => format!("{left} stops"),
        };
        let stops = format!("{stops}, about {}", rough_time(self.time.ahead(self.route)));
        return way_in_brief(self.map, self.route).map_or(stops.clone(), |way| return format!("{stops}: {way}"));
    }
}

pub(super) fn route_card(ui: &mut egui::Ui, checklist: &Checklist, way: PlannedWay<'_>) -> Option<ChecklistAction>
{
    let ahead = way.stops_ahead();
    let mut action = None;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            heading(ui, Icon::Route, &hints::story::YOUR_ROUTE);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, Icon::Remove, &hints::story::ROUTE_END).clicked()
                {
                    action = Some(ChecklistAction::EndRoute);
                }
                let [can_go_on, can_go_back] = [true, false].map(|forward| return way.route.can_step(forward));
                if !can_go_on && !can_go_back
                {
                    return;
                }
                let steps = [
                    (Icon::ChevronRight, &hints::story::ROUTE_ON, "Nothing is left to do after this stop.", can_go_on, true),
                    (Icon::ChevronLeft, &hints::story::ROUTE_BACK, "Nothing is left to do before this stop.", can_go_back, false),
                ];
                for (icon, hint, why_not, can_step, forward) in steps
                {
                    let said = hint.refused(if can_step { "" } else { why_not });
                    if ui.add_enabled_ui(can_step, |ui| return icon_button(ui, icon, said).clicked()).inner
                    {
                        action = Some(ChecklistAction::StepRoute(forward));
                    }
                }
            });
        });
        ui.label(theme::muted(ui, way.in_words(ahead.len()))).explained(&hints::story::ROUTE_LEFT);
        if let Some(minutes) = time_choice(ui, way.time, way.route)
        {
            action = Some(ChecklistAction::TakeTime(minutes));
        }
        for stop in ahead.iter().take(STOPS)
        {
            action = stop_row(ui, checklist, way.map, stop).or(action.take());
        }
        let more = ahead.len().saturating_sub(STOPS);
        if more > 0
        {
            ui.label(theme::muted(ui, format!("{more} more after {}", if more == 1 { "that" } else { "these" }))).explained(&hints::story::ROUTE_REST);
        }
    });
    return action;
}

fn stop_row(ui: &mut egui::Ui, checklist: &Checklist, map: &ShownMap, stop: &StopAhead<'_>) -> Option<ChecklistAction>
{
    let marker = map.stop_marker(stop.on_way.stop.first_item()?)?;
    let (colors, small) = (colors(ui), small_font());
    // A shop has the sign of what it sells, and says how much of that is left.
    let shop = map.venue_by_id(&marker.category);
    let sold = shop.and_then(|shop| return shop.left().next());
    let of = sold.unwrap_or(marker);
    let what = shop.map(to_buy).filter(|words| return !words.is_empty()).unwrap_or_else(|| return vec![map.category_name(&marker.category).to_string()]);
    let mut below: Vec<Piece> = what.into_iter().map(|words| return Piece::new(words, &small, colors.muted)).collect();
    let others = stop.on_way.stop.missing.len().saturating_sub(1);
    if others > 0
    {
        below.push(Piece::new(format!("{others} more there"), &small, colors.faint));
    }
    let is_next = stop.on_way.standing == StopStanding::Next;
    let along = distance_in_words(stop.on_way.way.0, checklist.is_in_metres).unwrap_or_default();
    // From stop to stop, as the list beside the map says it.
    let leg = stop.on_way.leg.and_then(|leg| return distance_in_words(leg.length, checklist.is_in_metres)).unwrap_or_default();
    let row = ItemRow {
        sign: sign_of_item(checklist, &of.category, &of.item_id, When::Now),
        name: &marker.item_name,
        person: marker.giver(),
        below,
        end: leg,
        end_color: if is_next { colors.text } else { colors.muted },
        is_open: None,
    };
    let row = row.show(ui);
    number_beside_tile(ui, row.rect, stop.number);
    let row = row.explained_by(|ui| about_stop(ui, map, (stop, marker), &along));
    let key = MarkerKey::of(marker);
    if row.clicked()
    {
        return Some(ChecklistAction::ShowOnMap { category: key.category, item: key.item });
    }
    return row.hovered().then_some(ChecklistAction::Point(key));
}

/// The card of a stop: what is to be done there, which stop it is, and how far along the way.
fn about_stop(ui: &mut egui::Ui, map: &ShownMap, (stop, marker): (&StopAhead<'_>, &MapMarker), along: &str)
{
    title_of_card(ui, &marker.item_name);
    facts_of_item(ui, marker.standing.as_ref(), None);
    let ink = colors(ui).text;
    let is_next = stop.on_way.standing == StopStanding::Next;
    let which = format!("Number {} of the route{}", stop.number, if is_next { ", and the next one" } else { "" });
    row(ui, "Stop", |ui| value(ui, &which, ink));
    if !along.is_empty()
    {
        row(ui, "Distance", |ui| value(ui, &format!("{along} along the way from where it goes on"), ink));
    }
    let others = stop.on_way.stop.missing.iter().skip(1).filter_map(|key| return map.stop_marker(key));
    let others: Vec<&str> = others.map(|other| return other.item_name.as_str()).collect();
    if !others.is_empty()
    {
        row(ui, "Also there", |ui| value(ui, &others.join(", "), ink));
    }
    hint_below(ui, &hints::story::ROUTE_STOP);
}

/// The number of the stop at the corner of its tile, as it stands at the mark on the map.
fn number_beside_tile(ui: &egui::Ui, row: Rect, number: usize)
{
    let number = ui.painter().layout_no_wrap(number.to_string(), theme::strong_font(ui.style(), NUMBER_SIZE), NUMBER_COLOR);
    let size = vec2((number.size().x + 7.0).max(NUMBER_SIDE), NUMBER_SIDE);
    let corner = pos2(row.left() + TILE_SIDE + 4.0, row.center().y + TILE_SIDE / 2.0 + 4.0);
    let plate = Align2::RIGHT_BOTTOM.anchor_size(corner, size);
    ui.painter().rect_filled(plate, CornerRadius::same(7), LINE_COLOR);
    let words = Align2::CENTER_CENTER.anchor_size(plate.center(), number.size());
    ui.painter().galley(words.min, number, NUMBER_COLOR);
}

impl ManagerWindow
{
    /// What the small map says above itself while it leads somewhere.
    pub(in super::super) fn title_of_way(&self) -> Option<&'static str>
    {
        let route = self.map_panel.route.as_ref()?;
        return route.next_stop().map(|_| return "The way there");
    }

    pub(super) fn step_route(&mut self, forward: bool)
    {
        if let (Some(route), Some(map)) = (&mut self.map_panel.route, &self.map_panel.map)
        {
            route.step(&map.model, forward);
        }
    }

    pub(super) fn take_route_time(&mut self, minutes: Option<u16>)
    {
        if let Some(map) = self.map_panel.map.clone()
        {
            self.map_panel.take_time(&map, minutes);
        }
    }

    pub(in super::super) fn end_route(&mut self)
    {
        (self.map_panel.route, self.map_panel.notice) = (None, None);
    }

    /// Lead to this place, first of all where a route is planned. The place that was
    /// the only one gives way to it, or is let go when it is the same.
    pub(super) fn turn_way_to(&mut self, place: &MarkerKey)
    {
        let Some(map) = self.map_panel.map.clone() else
        {
            return;
        };
        let route = self.map_panel.route.as_ref();
        let is_next = route.and_then(MapRoute::next_stop).is_some_and(|stop| return stop.missing.contains(place));
        let is_alone = route.is_some_and(|route| return route.way_ahead().count() <= 1);
        if is_alone
        {
            self.end_route();
        }
        if !is_next
        {
            self.map_panel.go_there(&map, place);
        }
    }
}

#[cfg(test)]
mod tests
{
    use std::sync::Arc;
    use super::*;
    use super::super::route_wish::{BesideRoute, RouteWish};
    use crate::capabilities::world_map::MarkerState;
    use crate::preferences::UiPreferences;
    use crate::window::sample_map;

    fn key(item: &str) -> MarkerKey
    {
        return MarkerKey { category: "tags".to_string(), item: item.to_string() };
    }

    /// A window whose map has these tags in a row, all missing, and the player at its start.
    fn window(name: &str, tags: [&str; 3]) -> ManagerWindow
    {
        let mut window = ManagerWindow::new(crate::test_support::test_fixture_root(name), UiPreferences::default());
        let mut map = sample_map();
        map.model.markers.truncate(1);
        let tag = map.model.markers.pop().expect("the sample has it");
        for (tag_id, along) in tags.into_iter().zip([10.0, 20.0, 30.0])
        {
            let mut marker = tag.clone();
            (marker.item_id, marker.state, marker.world) = (tag_id.to_string(), MarkerState::Missing, Some([along, 0.0]));
            map.model.markers.push(marker);
        }
        map.model.players = vec![map.model.live_player([0.0, 0.0])];
        window.map_panel.map = Some(Arc::new(map));
        return window;
    }

    fn stops(window: &ManagerWindow) -> Vec<String>
    {
        let route = window.map_panel.route.as_ref();
        return route.into_iter().flat_map(MapRoute::way_ahead).filter_map(|(_, stop)| return Some(stop.first_item()?.item.clone())).collect();
    }

    #[test]
    fn a_click_leads_to_one_place_another_to_the_next_and_the_same_lets_it_go()
    {
        let mut window = window("route-card-one", ["a", "b", "c"]);
        assert_eq!(window.title_of_way(), None);
        window.turn_way_to(&key("b"));
        assert_eq!((stops(&window), window.title_of_way()), (vec!["b".to_string()], Some("The way there")));
        window.turn_way_to(&key("c"));
        assert_eq!(stops(&window), ["c"], "nobody asked for a round");
        window.turn_way_to(&key("c"));
        assert!(window.map_panel.route.is_none());
    }

    #[test]
    fn a_route_through_chosen_places_leads_to_no_others()
    {
        let mut window = window("route-card-chosen", ["a", "b", "c"]);
        window.map_panel.person = Some("Nobody".to_string());
        let wish = RouteWish { beside: BesideRoute::Region("North".to_string()), places: vec![key("a"), key("c")] };
        window.plan_wished_route(wish, None, None);
        assert_eq!(stops(&window), ["a", "c"], "the map shows none of them, for they are in no region");
        assert_eq!((window.map_panel.region.as_deref(), window.map_panel.person.as_deref()), (Some("North"), None));
        let wish = RouteWish { beside: BesideRoute::Everything, places: vec![key("b")] };
        window.plan_wished_route(wish, None, None);
        assert_eq!(stops(&window), ["b"]);
        window.map_panel.want_route(None);
        assert_eq!(stops(&window).len(), 3, "the next one has all that are shown again");
    }

    #[test]
    fn a_planned_route_keeps_its_stops_whatever_is_clicked_on()
    {
        let mut window = window("route-card-planned", ["a", "b", "c"]);
        window.map_panel.want_route(None);
        assert_eq!(stops(&window), ["a", "b", "c"]);
        window.turn_way_to(&key("c"));
        assert_eq!(stops(&window), ["c", "a", "b"], "there first, and on from there");
        window.turn_way_to(&key("c"));
        assert_eq!(stops(&window).len(), 3, "that is where it leads already");
        window.step_route(true);
        assert_eq!(stops(&window), ["a", "b"]);
        window.step_route(false);
        assert_eq!(stops(&window).len(), 3);
        let way = PlannedWay::of(&window.map_panel).expect("a route is planned");
        assert_eq!(way.stops_ahead().iter().map(|stop| return stop.number).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(way.rows(), 4, "with its heading");
        assert!(way.in_words(3).starts_with("3 stops"));
        assert!(way.in_words(1).starts_with("1 stop") && !way.in_words(1).starts_with("1 stops"));
        assert_eq!(way.in_words(0), "Nothing on it is missing in this save any more.");
        window.end_route();
        assert!(window.map_panel.route.is_none());
    }
}
