//! The list beside the map: search, filters, the categories or the markers or
//! the user's pins, and the calibration controls.

use eframe::egui::{self, vec2};
use std::path::Path;
use super::MapAction;
use super::canvas::player_text;
use super::category_list::{ListedCategories, category_list};
use super::hidden_list::{hidden_list, hidden_markers};
use super::keys::search_id;
use super::marker_list::marker_list;
use super::own_map::{about_this_map, own_map_hint};
use super::own_pins::pin_list;
use super::stop_list::stop_list;
use super::super::chips::{NamePicker, choice, toggle};
use super::super::icons::{Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapListing, MapPanelState, ShownMap};
use crate::capabilities::world_map::regions::Tally;
use crate::capabilities::world_map::Danger;

/// One line of the controls at the bottom.
const LINE_HEIGHT: f32 = 22.0;

/// The height above the controls that the filters and a list need together.
const FILTERS_ROOM: f32 = 230.0;

/// The panel at the bottom of the sidebar.
const CONTROLS_PANEL: &str = "map_calibration";

/// The part the controls at the bottom may take before they scroll.
const CONTROLS_SHARE: f32 = 0.5;

/// The boxes that pick a person and a region.
const PICKER_WIDTH: f32 = 128.0;

/// The room that both of them need beside the filters.
const ONE_LINE: f32 = 476.0;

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
                action = about_this_map(ui, panel, map, game_root);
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
    if panel.route.is_none() && panel.listing == MapListing::Stops
    {
        panel.listing = MapListing::Categories;
    }
    let categories = ListedCategories::of(panel, map);
    listing_choice(ui, panel, map, categories.fitting.len());
    // What is searched for, and what is placed by hand, is in the markers.
    let is_picking = panel.calibrating || !panel.search.trim().is_empty();
    let clicked = match panel.listing
    {
        _ if is_picking => marker_list(ui, panel, map),
        MapListing::Markers => marker_list(ui, panel, map),
        MapListing::Stops => stop_list(ui, panel, map),
        MapListing::Pins => pin_list(ui, &panel.pins),
        MapListing::Hidden => hidden_list(ui, panel, map),
        MapListing::Categories => category_list(ui, panel, map, &categories),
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
    // A box does not go to the next line by itself; it would widen the list.
    let has_people = !map.model.people().is_empty();
    let is_one_line = !has_people || ui.available_width() >= ONE_LINE;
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
        if is_one_line
        {
            region_choice(ui, panel, map, PICKER_WIDTH);
            person_choice(ui, panel, map, PICKER_WIDTH);
            character_choice(ui, panel, map, PICKER_WIDTH);
        }
    });
    if !is_one_line
    {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            region_choice(ui, panel, map, width);
            person_choice(ui, panel, map, width);
        });
        if !map.model.characters().is_empty()
        {
            let width = ui.available_width();
            character_choice(ui, panel, map, width);
        }
    }
}

/// Which city or county is shown.
fn region_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, width: f32)
{
    let tallies = map.model.regions();
    let regions: Vec<(&str, Tally)> = tallies.regions().into_iter().map(|region| return (region, tallies.region(region))).collect();
    // One name for the whole map tells nothing apart.
    if regions.len() < 2
    {
        panel.region = None;
        return;
    }
    let before = panel.region.clone();
    let picker = NamePicker { id: "map_region", width, any: "Everywhere", before: "" };
    picker.show(ui, &mut panel.region, &regions).on_hover_text("Only what lies in one city or region, and how much of it is done");
    if panel.region != before
    {
        panel.fit_wanted = true;
        panel.outline_region(map);
    }
}

/// Whose missions are shown.
fn person_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, width: f32)
{
    let people = map.model.people();
    if people.is_empty()
    {
        panel.person = None;
        return;
    }
    let chosen = panel.person.clone();
    let done_for = |person: &str| {
        return map.model.tally(map.model.markers.iter().filter(|marker| return marker.person.as_deref() == Some(person)));
    };
    let people: Vec<(&str, Tally)> = people.into_iter().map(|person| return (person, done_for(person))).collect();
    let picker = NamePicker { id: "map_person", width, any: "From anyone", before: "From " };
    picker.show(ui, &mut panel.person, &people).on_hover_text("Only the missions that one person gives");
    if panel.person != chosen
    {
        panel.fit_wanted = panel.person.is_some();
    }
}

/// Whom the player is: what only another one can do is left out.
fn character_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, width: f32)
{
    let characters = map.model.characters();
    if characters.is_empty()
    {
        panel.character = None;
        return;
    }
    let done_by = |name: &String| {
        return map.model.tally(map.model.markers.iter().filter(|marker| return marker.can_be_done_by(name)));
    };
    let characters: Vec<(&str, Tally)> = characters.iter().map(|name| return (name.as_str(), done_by(name))).collect();
    let picker = NamePicker { id: "map_character", width, any: "Any character", before: "" };
    picker.show(ui, &mut panel.character, &characters).on_hover_text("Only what this character can do, with what anyone can do");
}

/// Going to where the player saved, and planning a route from there.
fn travel_line(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        // Without a map there is nowhere to go to.
        for (index, player) in map.model.players.iter().enumerate().filter(|_| return map.can_place_markers())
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
        if map.can_place_markers() && map.model.closed.iter().any(|area| return area.danger >= Danger::Police)
        {
            action = closed_choice(ui, panel).or(action.take());
        }
    });
    let unplaced = map.model.unplaced_players();
    if !unplaced.is_empty()
    {
        ui.label(theme::muted(ui, format!("The save has no place for {}", unplaced.join(" and "))));
    }
    return action;
}

/// Whether routes lead where the police waits.
fn closed_choice(ui: &mut egui::Ui, panel: &mut MapPanelState) -> Option<MapAction>
{
    let hint = "Routes leave out what lies where the police hunts you now. Turn this on to go there all the same.";
    if !icon_toggle(ui, Icon::Warning, "Into closed areas", panel.through_closed).on_hover_text(hint).clicked()
    {
        return None;
    }
    panel.through_closed = !panel.through_closed;
    // The route keeps its stops, and those in closed areas leave it or come back.
    return panel.route.as_ref().map(|route| return MapAction::TravelBy(route.travel(), route.order()));
}

/// Plan a route through what is shown and missing.
fn route_button(ui: &mut egui::Ui, map: &ShownMap) -> Option<MapAction>
{
    let hint = "A way through every marker that is shown, missing and can be done now. \
                What needs more money or skill than you have stays out, unless there is nothing else. \
                Hide categories or search first to leave the others out. \
                By land or by air, and in which order, is chosen beside the route. \
                Right-click the map to start from another place.";
    if map.model.players.is_empty()
    {
        return None;
    }
    let button = labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain);
    if let [_] = map.model.players.as_slice()
    {
        return button.on_hover_text(hint).clicked().then_some(MapAction::PlanRoute(None));
    }
    // More than one person can set out: the menu asks which.
    let menu = ui.id().with("route_from");
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(menu));
    }
    let mut action = None;
    egui::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            for player in &map.model.players
            {
                let name = player.name.as_deref().unwrap_or("where you saved");
                if ui.add(egui::Button::new(format!("From {name}")).frame(false).min_size(egui::vec2(0.0, 28.0))).clicked()
                {
                    action = Some(MapAction::PlanRoute(Some(player.world)));
                }
            }
        });
    });
    if !ui.memory(|memory| return memory.is_popup_open(menu))
    {
        button.on_hover_text(hint);
    }
    return action;
}

fn listing_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, categories: usize)
{
    let shown = map.model.markers.iter().filter(|marker| return panel.shows(map, marker)).count();
    let pins = panel.pins.pins().len();
    let hidden = hidden_markers(panel, map).len();
    let stops = panel.route.as_ref().map(|route| return route.stops().len());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if stops.is_some()
        {
            choice(ui, &mut panel.listing, MapListing::Stops, "Stops", stops)
                .on_hover_text("Where the planned route leads, one stop after the other.");
        }
        choice(ui, &mut panel.listing, MapListing::Categories, "Categories", Some(categories));
        choice(ui, &mut panel.listing, MapListing::Markers, "Markers", Some(shown));
        choice(ui, &mut panel.listing, MapListing::Pins, "Pins", Some(pins))
            .on_hover_text("Places you marked yourself. They are kept for this game, whatever the save.");
        // Things are hidden on their cards; until then there is nothing to list.
        if hidden > 0 || panel.listing == MapListing::Hidden
        {
            choice(ui, &mut panel.listing, MapListing::Hidden, "Hidden", Some(hidden))
                .on_hover_text("What you hid from the map. It is kept for this game, whatever the save.");
        }
    });
}

#[cfg(test)]
mod tests;
