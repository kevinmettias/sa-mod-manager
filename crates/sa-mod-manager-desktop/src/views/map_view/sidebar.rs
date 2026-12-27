//! The list beside the map: search, filters, the categories or the markers or
//! the user's pins, and the calibration controls.

use eframe::egui::{self, vec2};
use std::path::Path;
use super::MapAction;
use super::canvas::player_text;
use super::category_list::category_list;
use super::hidden_list::{hidden_list, hidden_markers};
use super::keys::search_id;
use super::marker_list::marker_list;
use super::own_map::{calibration_controls, map_notes, own_map_hint};
use super::own_pins::pin_list;
use super::route_line::travel_choice;
use super::super::chips::{choice, toggle};
use super::super::icons::{Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapListing, MapPanelState, ShownMap};
use crate::capabilities::world_map::Danger;

/// One line of the controls at the bottom.
const LINE_HEIGHT: f32 = 22.0;

/// The height above the controls that the filters and a list need together.
const FILTERS_ROOM: f32 = 230.0;

/// The panel at the bottom of the sidebar.
const CONTROLS_PANEL: &str = "map_calibration";

/// The part the controls at the bottom may take before they scroll.
const CONTROLS_SHARE: f32 = 0.5;

/// The box that picks a person, and the list that opens from it.
const PERSON_WIDTH: f32 = 128.0;
const PEOPLE_HEIGHT: f32 = 460.0;

/// The room of the icons in the search field.
const FIELD_ICON: f32 = 28.0;

pub(super) fn map_sidebar(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    game_root: &Path,
) -> Option<MapAction>
{
    if map.model.markers.is_empty()
    {
        ui.label(theme::strong(ui, "No markers", theme::SUBTITLE_SIZE));
        for note in map.model.notes()
        {
            ui.label(note.strip_prefix("No markers: ").unwrap_or(note));
        }
        ui.weak("The Completion tab still lists what this save has left to do.");
        ui.add_space(LINE_HEIGHT * 0.5);
        own_map_hint(ui, "You can add places or a picture of your own in", game_root);
        return None;
    }
    let mut action = None;
    // Opened in a low window, the controls scroll instead of leaving the
    // markers no room.
    let most = ui.available_height() * CONTROLS_SHARE;
    egui::TopBottomPanel::bottom(CONTROLS_PANEL).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 6))).show_inside(ui, |ui| {
        // The panel offers the height of the frame before, so a section that
        // opens has to ask for the height it was drawn with.
        let height_id = ui.id().with("controls_height");
        let wanted = ui.data(|data| return data.get_temp::<f32>(height_id)).unwrap_or(LINE_HEIGHT);
        let drawn = egui::ScrollArea::vertical()
            .id_salt("map_controls")
            .max_height(most)
            .min_scrolled_height(wanted.min(most))
            .show(ui, |ui| {
                action = calibration_controls(ui, panel, map, game_root);
                map_notes(ui, map, game_root);
            });
        if (drawn.content_size.y - wanted).abs() > 0.5
        {
            ui.data_mut(|data| data.insert_temp(height_id, drawn.content_size.y));
            ui.ctx().request_repaint();
        }
    });
    // With the controls open in a low window there is room for one list, and
    // that is the one a marker is picked from.
    let has_filters = ui.available_height() >= FILTERS_ROOM;
    search_field(ui, panel);
    if !has_filters
    {
        return marker_list(ui, panel, map).or(action);
    }
    filter_chips(ui, panel, map);
    if let Some(clicked) = travel_line(ui, panel, map)
    {
        action = Some(clicked);
    }
    ui.add_space(2.0);
    ui.separator();
    listing_choice(ui, panel, map);
    // What is searched for, and what is placed by hand, is in the markers.
    let is_picking = panel.calibrating || !panel.search.trim().is_empty();
    let clicked = match panel.listing
    {
        _ if is_picking => marker_list(ui, panel, map),
        MapListing::Markers => marker_list(ui, panel, map),
        MapListing::Pins => pin_list(ui, &panel.pins),
        MapListing::Hidden => hidden_list(ui, panel, map),
        MapListing::Categories =>
        {
            category_list(ui, panel, map);
            None
        }
    };
    return clicked.or(action);
}

fn search_field(ui: &mut egui::Ui, panel: &mut MapPanelState)
{
    let field = egui::TextEdit::singleline(&mut panel.search)
        .id(search_id())
        .desired_width(f32::INFINITY)
        .margin(egui::Margin { left: 32, right: 32, top: 6, bottom: 6 })
        .hint_text("Search names, people, districts and notes");
    let search = ui.add(field);
    let ink = colors(ui).muted;
    Icon::Search.paint(ui.painter(), egui::pos2(search.rect.left() - 15.0, search.rect.center().y), 15.0, ink);
    if !panel.search.is_empty()
    {
        let close = egui::Rect::from_center_size(
            egui::pos2(search.rect.right() + 16.0, search.rect.center().y),
            vec2(FIELD_ICON, FIELD_ICON),
        );
        let clear = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close), |ui| return icon_button(ui, Icon::Close, "Clear the search"));
        if clear.inner.clicked()
        {
            panel.search.clear();
        }
    }
    let search = search.on_hover_text("Enter shows all hits on the map (Ctrl+F)");
    if search.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter))
    {
        panel.fit_wanted = true;
    }
}

/// Which markers are drawn, whatever their category.
fn filter_chips(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    ui.horizontal_wrapped(|ui| {
        toggle(ui, &mut panel.only_missing, Icon::Flag, "Missing").on_hover_text("Leave out what is done");
        if map.model.progress.story.is_some()
        {
            toggle(ui, &mut panel.only_now, Icon::Clock, "Can do now").on_hover_text(
                "Only what is left and can be done at this point of the story. A marker with a ring is one whose time ends.",
            );
        }
        else
        {
            // Remembered from a package that told a story; nothing here could take it back.
            panel.only_now = false;
        }
        person_choice(ui, panel, map);
    });
}

/// Whose missions are shown.
fn person_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    let people = map.model.people();
    if people.is_empty()
    {
        panel.person = None;
        return;
    }
    let chosen = panel.person.clone();
    let text = chosen.as_deref().map_or_else(|| return "From anyone".to_string(), |person| return format!("From {person}"));
    let list = egui::ComboBox::from_id_salt("map_person").selected_text(text).width(PERSON_WIDTH).truncate().height(PEOPLE_HEIGHT);
    let shown = list.show_ui(ui, |ui| {
        ui.selectable_value(&mut panel.person, None, "From anyone");
        for person in people
        {
            let given = map.model.markers.iter().filter(|marker| return marker.person.as_deref() == Some(person));
            let (all, left) = given.fold((0usize, 0usize), |(all, left), marker| {
                return (all.saturating_add(1), left.saturating_add(usize::from(marker.is_open())));
            });
            let count = if left == 0 { "all done".to_string() } else { format!("{left} of {all} left") };
            ui.selectable_value(&mut panel.person, Some(person.to_string()), format!("{person}   {count}"));
        }
    });
    shown.response.on_hover_text("Only the missions that one person gives");
    if panel.person != chosen
    {
        panel.fit_wanted = panel.person.is_some();
    }
}

/// Going to where the player saved, and planning a route from there.
fn travel_line(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        for (index, player) in map.model.players.iter().enumerate()
        {
            let text = match &player.name
            {
                Some(name) => name.clone(),
                None if player.is_start => "Where the game goes on".to_string(),
                None => "Where you saved".to_string(),
            };
            if labeled_button(ui, Icon::Locate, &text, Weight::Plain).on_hover_text(player_text(player)).clicked()
            {
                action = Some(MapAction::GoToPlayer(index));
            }
        }
        if panel.route.is_some()
        {
            if labeled_button(ui, Icon::Remove, "Remove route", Weight::Plain).on_hover_text("Take the lines off the map").clicked()
            {
                action = Some(MapAction::EndRoute);
            }
        }
        else if map.can_place_markers()
        {
            action = route_button(ui, map).or(action.take());
        }
    });
    if map.can_place_markers()
    {
        action = route_settings(ui, panel, map).or(action);
    }
    return action;
}

/// How routes are travelled, and whether they lead where the police waits.
fn route_settings(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    let has_closed = map.model.closed.iter().any(|area| return area.danger >= Danger::Police);
    ui.horizontal_wrapped(|ui| {
        if let Some(travel) = travel_choice(ui, map, panel.travel)
        {
            action = Some(MapAction::TravelBy(travel));
        }
        if has_closed
        {
            let was = panel.through_closed;
            let hint = "Routes leave out what lies where the police hunts you now. Turn this on to go there all the same.";
            if icon_toggle(ui, Icon::Warning, "Into closed areas", was).on_hover_text(hint).clicked()
            {
                panel.through_closed = !was;
            }
            if panel.through_closed != was
                && let Some(route) = &panel.route
            {
                action = Some(MapAction::PlanRoute(route.here()));
            }
        }
    });
    return action;
}

/// Plan a route through what is shown and missing.
fn route_button(ui: &mut egui::Ui, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    let hint = "A way through every marker that is shown, missing and can be done now. \
                Hide categories or search first to leave the others out. \
                Right-click the map to start from another place.";
    match map.model.players.as_slice()
    {
        [] =>
        {}
        [player] =>
        {
            if labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain).on_hover_text(hint).clicked()
            {
                action = Some(MapAction::PlanRoute(player.world));
            }
        }
        players =>
        {
            let menu = ui.menu_button("Plan a route", |ui| {
                for player in players
                {
                    let name = player.name.as_deref().unwrap_or("where you saved");
                    if ui.button(format!("From {name}")).clicked()
                    {
                        action = Some(MapAction::PlanRoute(player.world));
                        ui.close_menu();
                    }
                }
            });
            menu.response.on_hover_text(hint);
        }
    }
    return action;
}

fn listing_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    let shown = map.model.markers.iter().filter(|marker| return panel.shows(map, marker)).count();
    let pins = panel.pins.pins().len();
    let hidden = hidden_markers(panel, map).len();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        choice(ui, &mut panel.listing, MapListing::Categories, "Categories", Some(map.model.layout.layers.len()));
        choice(ui, &mut panel.listing, MapListing::Markers, "Markers", Some(shown));
        choice(ui, &mut panel.listing, MapListing::Pins, "Pins", Some(pins))
            .on_hover_text("Places you marked yourself. They are kept for this game, whatever the save.");
        choice(ui, &mut panel.listing, MapListing::Hidden, "Hidden", Some(hidden))
            .on_hover_text("What you hid from the map. It is kept for this game, whatever the save.");
    });
}

#[cfg(test)]
mod tests;
