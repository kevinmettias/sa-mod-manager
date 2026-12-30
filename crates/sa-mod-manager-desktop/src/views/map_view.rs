//! The Map tab: a category sidebar with counts, the zoomable map with its
//! markers, the selected marker's card, and the user's own calibration.

use eframe::egui;
use super::super::state::UiTab;
use super::super::window::{MapChanges, MapReading, ManagerWindow, MarkerKey, ShownMap, Wish};
use crate::capabilities::world_map::MarkerState;
use crate::capabilities::world_map::pins::{Hiding, MapPin};
use crate::capabilities::world_map::route::{StopOrder, Travel};
use crate::theme;
use super::page_outline::come_out_of_outline;
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use std::path::{Path, PathBuf};

mod area_boundary;
mod asked_leg;
mod bubble;
mod canvas;
mod card_beside;
mod changed_places;
mod changes_card;
mod colored_ground;
mod category_list;
mod category_spotlight;
mod closed_areas;
mod closed_line;
mod district_shares;
mod flight_canvas;
mod floating_windows;
mod found_places;
mod further_places;
mod ground_overlays;
mod ground_switch;
mod hidden_list;
mod laid_land;
mod land_card;
mod side_by_side;
mod hover_card;
mod item_ring;
mod keys;
pub(super) mod land_around;
mod landings;
mod lettering;
mod making_room;
mod map_outline;
mod mark_legend;
mod mark_motion;
mod marker_card;
mod marker_list;
mod markers;
mod name_motion;
mod name_room;
mod next_places;
mod next_tag;
mod no_map;
mod on_the_ground;
mod open_sea;
mod own_map;
mod own_pins;
mod painted_sign;
mod person_names;
pub(super) mod phone_places;
pub(super) mod pickup_note;
mod pointed;
mod place;
pub(super) mod route_line;
pub(super) mod rows_in_sight;
pub(super) mod saved_spot;
mod session_card;
mod session_strip;
mod sidebar;
mod small_map;
pub(super) mod stop_list;
mod stop_numbers;
mod useful_spots;
mod venue_card;
pub(super) mod venue_list;
mod venue_marks;
mod turn_sign;
mod view_controls;
mod way_sign;
mod what_follows;

pub(super) use self::pointed::light_row;

use self::canvas::map_canvas;
use self::flight_canvas::{bring_the_world, flight_canvas};
use self::changes_card::changes_card;
use self::land_card::{land_card, land_list};
use self::map_outline::{ground_outline, list_outline};
use self::marker_card::{CardFacts, OnRoute, marker_card, near_to};
use self::no_map::{has_no_map, no_map_card};
use self::own_pins::pin_card;
use self::floating_windows::{WindowsOverMap, card_over_map};
use self::route_line::route_bar;
use self::sidebar::map_sidebar;
use self::venue_card::venue_card;

/// The list opens as wide as its buttons need, and in a wide window with room
/// for whole names.
const SIDEBAR_WIDTH: f32 = 352.0;
const WIDEST_SIDEBAR: f32 = 490.0;
const SIDEBAR_SHARE: f32 = 0.21;
const NARROWEST_SIDEBAR: f32 = 250.0;

/// The panel at the left for the list, on a page as wide as this.
fn sidebar_panel(page: f32) -> egui::SidePanel
{
    return egui::SidePanel::left("map_sidebar")
        .resizable(true)
        .default_width((page * SIDEBAR_SHARE).clamp(SIDEBAR_WIDTH, WIDEST_SIDEBAR))
        .min_width(NARROWEST_SIDEBAR)
        .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 10, top: 2, bottom: 0 }));
}

/// What the user did on the map, applied after it is drawn.
enum MapAction
{
    /// Select the marker at this place in the model's list and go to it.
    GoTo(usize),
    /// Show in three dimensions what it looks like where this marker is.
    SeePlace(MarkerKey),
    /// Show in three dimensions what is at this place of the world, such as a room behind a door.
    SeeSpot([f64; 2]),
    /// Select it where it is.
    Select(usize),
    /// The pointer is on it in the card of another one.
    PointAt(MarkerKey),
    /// Go to the district of this name.
    Visit(String),
    /// The same for one item of several at a place.
    SelectAlone(usize),
    /// Let this place stand for what can be begun there, and select this marker of
    /// it. The map goes there when it was picked from a list.
    BeginAt { place: [f64; 2], marker: MarkerKey, goes_there: bool },
    Deselect,
    /// Show the boundary of the city or district with this name, or take it away.
    Outline(String),
    /// Bring the places of this kind that serve the selected item into view, by their place
    /// in the model's list.
    ShowServing(usize),
    /// Open the card of a place that many items share, such as a shop, where it is.
    SelectVenue(MarkerKey),
    /// Go there as well.
    GoToVenue(MarkerKey),
    /// Bring all places of this name into view, and open the card of the nearest.
    ShowVenues(String),
    /// Open the checklist at this category.
    ListCategory(String),
    /// Plan the way through the shops where something can be bought now.
    PlanShopping,
    /// Show it beside the others that are shown, or take it out from among them.
    OutlineToo(String),
    /// The selected marker belongs at this picture point, 0 to 1 on both axes.
    PlaceSelected(egui::Pos2),
    ClearCalibration,
    /// Mark the selected item by hand; the save does not record it.
    MarkSelected(Option<bool>),
    /// Ask for the selected item to be done, or not, in the save.
    WantSelected(bool),
    /// Go to where one of the player's characters was when the game was saved.
    GoToPlayer(usize),
    /// Open the save editor on the selected item's record.
    EditSelected,
    /// Keep this note on the selected item; an empty one takes it away.
    NoteSelected(String),
    /// Set a pin at a place of the world.
    AddPin([f64; 2]),
    SelectPin(u32),
    GoToPin(u32),
    ChangePin(MapPin),
    RemovePin(u32),
    /// Plan the way from here through every shown marker that is missing.
    /// From this place, or from where the game goes on.
    PlanRoute(Option<[f64; 2]>),
    /// The route that waits for its start begins here.
    StartRouteAt([f64; 2]),
    DropAskedRoute,
    /// Go to this item from where the game goes on; first of all, where a route is
    /// planned.
    GoThere(MarkerKey),
    /// Go to the stop after this one, or before it.
    StepRoute(bool),
    ShowStop,
    /// Go on with this stop of the route.
    GoToStop(usize),
    /// Leave this stop out of the route.
    LeaveOut(usize),
    EndRoute,
    /// Go along the route to show where it leads.
    RideAlong,
    /// Stand still on that way, or go on.
    HoldRide,
    /// Go along it faster, or no longer.
    HurryRide,
    EndRide,
    /// Travel routes by land or by air from now on, and in this order.
    TravelBy(Travel, StopOrder),
    /// Lead the route through what fits into so many minutes, or through all.
    TakeTime(Option<u16>),
    /// Hide these items in this way, or show them again.
    Hide(Vec<MarkerKey>, Option<Hiding>),
    /// Write the map to a picture file with a longer side of so many pixels.
    SavePicture(usize),
    /// Go to the item with this name.
    GoToName(String),
    CopyText(String),
    /// Go for this category, or no longer.
    TurnGoal(String),
}

impl ManagerWindow
{
    /// Read the map of the save that is shown, when it is not read yet.
    pub(crate) fn follow_map(&mut self, context: &egui::Context)
    {
        let install_root = self.game_root();
        let is_running = self.is_game_running();
        self.map_panel.goals.clone_from(&self.completion.goals);
        if self.map_panel.land_shown
        {
            self.shelf.find(context, &install_root);
            let games: Vec<(String, PathBuf)> = self.shelf.games().iter().filter(|game| return game.is_there).map(|game| return (game.name.clone(), game.root.clone())).collect();
            self.map_panel.other_lands.follow(context, &games, &install_root);
        }
        self.map_panel.follow(context, &self.save_source, MapReading {
            install_root: &install_root,
            marks: &self.completion.marks,
            is_running,
        });
    }

    /// Show what changed since the save before, once the checklist has compared the two.
    fn follow_wanted_changes(&mut self, context: &egui::Context, install_root: &Path)
    {
        if !self.map_panel.changes_wanted
        {
            return;
        }
        self.completion.follow(context, &self.save_source, install_root);
        if self.completion.is_loading() || self.completion.since.is_loading() || self.map_panel.is_loading()
        {
            return;
        }
        let since = &mut self.completion.since;
        if since.shown.as_ref().is_some_and(|shown| return shown.is_later)
        {
            // The checklist looks ahead to a later save. This is about the one before.
            since.choose(None);
            return;
        }
        self.map_panel.changes_wanted = false;
        let notice = match (&since.shown, &since.error)
        {
            (Some(shown), _) =>
            {
                self.map_panel.show_changes(MapChanges::of_saves(shown));
                self.map_panel.changes.is_none().then(|| return "Nothing on this map changed since the save before.".to_string())
            }
            (None, Some(error)) => Some(format!("The save before could not be compared: {error}")),
            (None, None) => Some("There is no save before this one to compare it with.".to_string()),
        };
        if notice.is_some()
        {
            self.map_panel.notice = notice;
        }
    }

    /// Keep the times of playing up to date while the map shows one of them.
    fn follow_session(&mut self, context: &egui::Context, install_root: &Path)
    {
        if self.map_panel.session.is_none()
        {
            return;
        }
        self.completion.history.is_wanted = true;
        self.completion.follow(context, &self.save_source, install_root);
        let each = self.play_sessions();
        let is_reading = self.completion.is_loading() || self.completion.history.is_loading();
        let error = self.completion.error.as_ref().or(self.completion.history.error.as_ref());
        self.map_panel.take_sessions(&each, (is_reading, error));
    }

    /// How fast the player gets on, for a route that is to fit into an evening. The saves
    /// are read for it once a route is planned.
    fn follow_pace(&mut self, context: &egui::Context, install_root: &Path)
    {
        if self.map_panel.route.is_none()
        {
            return;
        }
        self.completion.follow(context, &self.save_source, install_root);
        let pace = crate::workspace::seconds_for_one(&self.play_sessions());
        self.map_panel.take_pace(pace);
    }

    pub(crate) fn map_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        let install_root = self.game_root();
        self.follow_map(ui.ctx());
        self.follow_wanted_changes(ui.ctx(), &install_root);
        self.follow_session(ui.ctx(), &install_root);
        self.follow_pace(ui.ctx(), &install_root);
        let map = self.map_panel.map.clone();
        self.save_picker(ui, &PickerStatus {
            shown: map.as_ref().map(|map| return &map.save),
            beside: map.as_ref().and_then(|map| return map.model.beside_save),
            is_loading: self.map_panel.is_loading(),
            // Without a map its ground says so.
            reading: map.as_ref().map(|_| return "Reading the save..."),
        });
        if let Some(map) = map.as_ref().filter(|_| return !self.map_panel.is_loading())
        {
            self.completion.save_marks.follow_shown(&map.save, |category, item| {
                let markers = &map.model.markers;
                let marker = markers.iter().find(|marker| return marker.item_id == item && marker.category == category)?;
                return Some(marker.state == MarkerState::Done);
            });
        }
        self.save_marks_bar(ui);
        ui.add_space(4.0);
        // The list says anew what the pointer is on, if there is a list.
        self.map_panel.pointed = self.map_panel.pointed_in_card.take();
        if let Some(error) = self.map_panel.error.clone()
        {
            self.page_failure(ui, "The map cannot be shown", &error, map.is_some());
        }
        let page = ui.available_rect_before_wrap();
        let Some(map) = map else
        {
            if self.map_panel.is_loading()
            {
                if !self.map_panel.list_folded
                {
                    sidebar_panel(page.width()).show_inside(ui, list_outline);
                }
                egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, ground_outline);
            }
            return;
        };
        if has_no_map(&map)
        {
            if no_map_card(ui, &map, &install_root)
            {
                self.tab = UiTab::Completion;
            }
            return;
        }
        let mut action = None;
        // Without a picture the list is all there is, and it says why.
        self.map_panel.pointed_category = None;
        if !self.map_panel.list_folded || map.picture.is_none()
        {
            sidebar_panel(page.width()).show_inside(ui, |ui| {
                action = if self.map_panel.land_shown { land_list(ui, &mut self.map_panel, &map) } else { map_sidebar(ui, &mut self.map_panel, &map, &install_root) };
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, |ui| {
            let canvas = ui.available_rect_before_wrap();
            self.map_panel.is_covered = self.save_editor.open || self.mod_info.is_some();
            let card = match (self.map_panel.land_shown, self.map_panel.list_folded)
            {
                (true, true) => land_card(ui, canvas, &mut self.map_panel, &map),
                // It is in the place of the list.
                (true, false) => None,
                (false, _) => changes_card(ui, canvas, &mut self.map_panel, &map),
            };
            action = card.or(action.take());
            let is_flight = map.has_world() && self.map_panel.flight.is_ready();
            if !is_flight
            {
                bring_the_world(ui, &mut self.map_panel, canvas);
            }
            let clicked = if is_flight { flight_canvas(ui, &mut self.map_panel, &map) } else { map_canvas(ui, &mut self.map_panel, &map) };
            if let Some(clicked) = clicked
            {
                action = Some(clicked);
            }
            if let Some(pin) = self.map_panel.pins.selected_pin()
            {
                action = pin_card(ui, canvas, &map, pin, self.map_panel.pins.edition()).or(action.take());
            }
            else if let Some(marker) = self.map_panel.selected_marker(&map)
            {
                let wanted = self.completion.save_marks.wanted(&marker.category, &marker.item_id);
                let note = self.map_panel.pins.note(&marker.category, &marker.item_id).unwrap_or_default();
                let edition = self.map_panel.pins.edition();
                let hiding = self.map_panel.pins.hiding(marker);
                let (category, item) = (marker.category.as_str(), marker.item_id.as_str());
                let is_open = marker.state == MarkerState::Unknown || map.model.progress.is_marked_by_hand(category, item);
                let by_hand = self.completion.marks.get(category, item).filter(|_| return is_open);
                let refused = self.marks_refused(&map.save);
                let is_alone = self.map_panel.is_alone;
                let on_route = OnRoute::of(&self.map_panel, marker);
                let near = near_to(&self.map_panel, &map, marker);
                let world = self.map_panel.flight.known_world();
                let how_high = map.place(marker).and_then(|place| return world?.how_high(place, map.height_at(place)?));
                let facts = CardFacts { game_root: &install_root, wanted, refused, by_hand, note, edition, hiding, is_alone, on_route, near: &near, how_high };
                let ground = WindowsOverMap::of(ui.ctx(), &self.map_panel, &map).ground_of_card(canvas);
                if let Some(menu) = self.map_panel.card_menu_wanted.take()
                {
                    ui.memory_mut(|memory| memory.open_popup(menu.id()));
                }
                action = marker_card(ui, ground, &map, marker, &facts).or(action.take());
            }
            else if let Some(venue) = self.map_panel.selected_venue(&map)
            {
                let ground = WindowsOverMap::of(ui.ctx(), &self.map_panel, &map).ground_of_card(canvas);
                action = venue_card(ui, ground, &map, venue).or(action.take());
            }
            action = route_bar(ui, canvas, &self.map_panel, &map).or(action.take());
            if let Some(card) = card_over_map(ui.ctx(), &self.map_panel, &map)
            {
                let floor = WindowsOverMap::of(ui.ctx(), &self.map_panel, &map).top_of_bar(canvas);
                self.map_panel.uncover(&map, canvas, (card, floor));
            }
        });
        come_out_of_outline(ui, map_outline::PAGE, (page, 0), theme::colors(ui).window);
        if let Some(action) = action
        {
            self.apply_map_action(&map, action, ui.ctx());
        }
    }

    fn apply_map_action(&mut self, map: &ShownMap, action: MapAction, context: &egui::Context)
    {
        // Whoever changes the route no longer wants to be shown the one before.
        let is_about_route = matches!(
            action,
            MapAction::StepRoute(_) | MapAction::ShowStop | MapAction::GoToStop(_) | MapAction::LeaveOut(_) | MapAction::EndRoute | MapAction::TravelBy(..)
                | MapAction::TakeTime(_) | MapAction::PlanRoute(_) | MapAction::StartRouteAt(_) | MapAction::GoThere(_) | MapAction::PlanShopping
        );
        if is_about_route
        {
            self.map_panel.end_ride(false);
        }
        match action
        {
            MapAction::PointAt(key) =>
            {
                // The map under the card was drawn before it.
                if self.map_panel.pointed.as_ref() != Some(&key)
                {
                    context.request_repaint();
                }
                self.map_panel.pointed_in_card = Some(key);
            }
            MapAction::GoTo(index) =>
            {
                if let Some(marker) = map.model.markers.get(index)
                {
                    self.map_panel.look_at(map, marker);
                }
            }
            MapAction::SeePlace(key) =>
            {
                if let Some(marker) = map.marker(&key)
                {
                    self.map_panel.visit(map, marker);
                }
            }
            MapAction::SeeSpot(world) =>
            {
                self.map_panel.look_at_place(map, world);
                if let Some(point) = map.place_of(world).filter(|_| return map.has_world())
                {
                    self.map_panel.live.is_followed = false;
                    self.map_panel.flight.visit(point, map.height_at(point));
                }
            }
            MapAction::Select(index) =>
            {
                if let Some(marker) = map.model.markers.get(index)
                {
                    self.map_panel.select(marker);
                }
            }
            MapAction::SelectAlone(index) =>
            {
                if let Some(marker) = map.model.markers.get(index)
                {
                    self.map_panel.select_alone(marker);
                }
            }
            MapAction::BeginAt { place, marker, goes_there } =>
            {
                self.map_panel.begin_at(place);
                if let Some(marker) = map.marker(&marker)
                {
                    self.map_panel.select(marker);
                }
                if goes_there
                {
                    self.map_panel.look_at_place(map, place);
                }
            }
            MapAction::Deselect =>
            {
                // The card goes first, and the boundaries with the next click.
                if self.map_panel.selected.is_none() && self.map_panel.pins.selected.is_none()
                {
                    self.map_panel.outlined.clear();
                }
                self.map_panel.selected = None;
                self.map_panel.pins.selected = None;
                self.map_panel.notice = None;
            }
            MapAction::Outline(name) => self.map_panel.outline(name),
            MapAction::Visit(name) => self.map_panel.outline_all(vec![name]),
            MapAction::ShowServing(kind) => self.map_panel.go_to_serving(kind),
            MapAction::SelectVenue(key) => self.map_panel.select_venue(key),
            MapAction::GoToVenue(key) =>
            {
                self.map_panel.go_to_venue(map, key);
            }
            MapAction::ShowVenues(name) => self.map_panel.look_at_venues(map, &name),
            MapAction::PlanShopping =>
            {
                self.map_panel.want_shopping(Vec::new());
                context.request_repaint();
            }
            MapAction::ListCategory(category) =>
            {
                self.completion.list_category(category);
                self.tab = UiTab::Completion;
            }
            MapAction::OutlineToo(name) => self.map_panel.outline_too(map, &name),
            MapAction::SelectPin(id) =>
            {
                self.map_panel.select_pin(id);
            }
            MapAction::GoToPin(id) => self.map_panel.look_at_pin(map, id),
            MapAction::AddPin(place) =>
            {
                self.map_panel.selected = None;
                let kept = self.map_panel.pins.add(place);
                self.report_unkept(kept);
            }
            MapAction::ChangePin(pin) => self.map_panel.pins.change(pin),
            MapAction::RemovePin(id) =>
            {
                let kept = self.map_panel.pins.remove(id);
                self.report_unkept(kept);
            }
            MapAction::NoteSelected(note) =>
            {
                if let Some(key) = self.map_panel.selected.clone()
                {
                    self.map_panel.pins.set_note(&key.category, &key.item, &note);
                }
            }
            MapAction::TurnGoal(category) => self.completion.turn_goal(category),
            MapAction::PlanRoute(start) =>
            {
                self.map_panel.want_route(start);
                context.request_repaint();
            }
            MapAction::StartRouteAt(start) =>
            {
                self.map_panel.start_route_at(start);
                context.request_repaint();
            }
            MapAction::DropAskedRoute => self.map_panel.drop_asked_route(),
            MapAction::GoThere(key) => self.map_panel.go_there(map, &key),
            MapAction::RideAlong => self.map_panel.ride_along(map),
            MapAction::EndRide => self.map_panel.end_ride(true),
            MapAction::HoldRide | MapAction::HurryRide =>
            {
                if let Some(way) = &mut self.map_panel.shown_way
                {
                    let turned = if matches!(action, MapAction::HoldRide) { &mut way.ride.is_held } else { &mut way.ride.is_hurried };
                    *turned = !*turned;
                }
                context.request_repaint();
            }
            MapAction::StepRoute(forward) =>
            {
                if let Some(route) = &mut self.map_panel.route
                {
                    route.step(&map.model, forward);
                }
                self.map_panel.look_at_stop(map);
            }
            MapAction::ShowStop =>
            {
                // Who asks to see it leaves the player for that.
                self.map_panel.live.is_followed = false;
                self.map_panel.look_at_stop(map);
            }
            MapAction::GoToStop(index) => self.map_panel.go_to_stop(map, index),
            MapAction::LeaveOut(index) => self.map_panel.leave_out(map, index),
            MapAction::EndRoute =>
            {
                self.map_panel.route = None;
                self.map_panel.notice = None;
            }
            MapAction::TravelBy(travel, order) =>
            {
                self.map_panel.travel_by(map, travel, order);
                context.request_repaint();
            }
            MapAction::TakeTime(minutes) =>
            {
                self.map_panel.take_time(map, minutes);
                context.request_repaint();
            }
            MapAction::Hide(keys, hiding) =>
            {
                let kept = self.map_panel.hide(map, &keys, hiding);
                self.report_unkept(kept);
            }
            MapAction::GoToName(name) =>
            {
                if let Some(marker) = map.model.markers.iter().find(|marker| return marker.item_name == name)
                {
                    self.map_panel.look_at(map, marker);
                }
            }
            MapAction::CopyText(text) => context.copy_text(text),
            MapAction::SavePicture(longest) => self.save_map_picture(map, longest, context),
            MapAction::GoToPlayer(player) => self.map_panel.look_at_player(map, player),
            MapAction::WantSelected(done) =>
            {
                if let Some(marker) = self.map_panel.selected_marker(map)
                {
                    let wish = Wish { done, is_done: marker.state == MarkerState::Done };
                    self.stage_mark(&map.save, &marker.category, &marker.item_id, wish);
                }
            }
            MapAction::PlaceSelected(point) =>
            {
                let game_root = self.game_root();
                self.map_panel.add_calibration_pair(&game_root, point);
            }
            MapAction::ClearCalibration =>
            {
                let game_root = self.game_root();
                self.map_panel.clear_calibration(&game_root);
            }
            MapAction::EditSelected =>
            {
                if let Some(key) = self.map_panel.selected.clone()
                {
                    let wanted = WantedItem { category: &key.category, id: &key.item };
                    self.open_save_editor_at(&map.save.place, &map.save.path, &wanted);
                }
            }
            MapAction::MarkSelected(done) =>
            {
                if let Some(key) = self.map_panel.selected.clone()
                {
                    if let Err(reason) = self.completion.mark(&key.category, &key.item, done)
                    {
                        self.last_error = Some(reason);
                    }
                    self.map_panel.marks_changed();
                }
            }
        }
    }

    /// Say so when a pin or a note could not be written.
    pub(crate) fn report_unkept(&mut self, kept: Result<(), String>)
    {
        if let Err(reason) = kept
        {
            self.last_error = Some(reason);
        }
    }
}
