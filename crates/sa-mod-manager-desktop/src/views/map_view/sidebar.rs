//! The list beside the map: search, filters, the categories or the markers or
//! the user's pins, and the calibration controls.

use eframe::egui::{self, vec2};
use std::path::Path;
use super::MapAction;
use super::category_list::{ListedCategories, category_list, category_tools, tools_width};
use super::hidden_list::{hidden_list, hidden_markers};
use super::keys::search_id;
use super::marker_list::marker_list;
use super::own_map::{about_this_map, own_map_hint};
use super::own_pins::pin_list;
use super::stop_list::stop_list;
use super::venue_list::{listed_venues, venue_list};
use super::super::chips::{Chip, NamePicker, choice, toggle};
use super::super::hint::Explained;
use super::super::hints::map_lists as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapListing, MapPanelState, ShownMap};
use crate::capabilities::world_map::regions::Tally;

/// One line of the controls at the bottom.
const LINE_HEIGHT: f32 = 22.0;

/// The height above the controls that the filters and a list need together.
const FILTERS_ROOM: f32 = 230.0;

/// The height from which on the notes have a line under the stops of a route, which
/// has more lines of its own above the list.
const NOTES_UNDER_STOPS: f32 = 400.0;

/// The panel at the bottom of the sidebar.
const CONTROLS_PANEL: &str = "map_calibration";

/// The part the controls at the bottom may take before they scroll.
const CONTROLS_SHARE: f32 = 0.5;

/// The boxes that pick a person and a region.
const PICKER_WIDTH: f32 = 128.0;

/// How three of them share a line of the sidebar: region, person and character.
const THREE_BOXES: [f32; 3] = [0.335, 0.36, 0.305];

/// The room that both of them need beside the filters.
const ONE_LINE: f32 = 476.0;

/// From this width on every list tells how much it has.
const ALL_COUNTS_ROOM: f32 = 420.0;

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
        ui.label(theme::strong(ui, "No markers", theme::SUBTITLE_SIZE)).explained(&hints::NO_MARKERS);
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
    let has_notes = panel.route.is_none() || panel.calibrating || ui.available_height() >= NOTES_UNDER_STOPS;
    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 6));
    egui::TopBottomPanel::bottom(CONTROLS_PANEL).frame(frame).show_animated_inside(ui, has_notes, |ui| {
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
    action = filter_chips(ui, panel, map).or(action);
    unplaced_people(ui, map);
    ui.add_space(2.0);
    ui.separator();
    if panel.route.is_none() && panel.listing == MapListing::Stops
    {
        panel.listing = MapListing::Categories;
    }
    if panel.listing == MapListing::Places && map.model.venues.is_empty()
    {
        panel.listing = MapListing::Categories;
    }
    panel.list_what_is_found();
    let categories = ListedCategories::of(panel, map);
    // What is placed by hand is picked from the markers.
    let is_picking = panel.calibrating;
    listing_choice(ui, panel, map, &categories, is_picking);
    let clicked = match panel.listing
    {
        _ if is_picking => marker_list(ui, panel, map),
        MapListing::Markers => marker_list(ui, panel, map),
        MapListing::Stops => stop_list(ui, panel, map),
        MapListing::Pins => pin_list(ui, &panel.pins),
        MapListing::Hidden => hidden_list(ui, panel, map),
        MapListing::Places => venue_list(ui, panel, map),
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
        let clear = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close), |ui| return icon_button(ui, Icon::Close, &hints::CLEAR_SEARCH));
        if clear.inner.clicked()
        {
            panel.search.clear();
        }
    }
    let search = search.explained(&hints::SEARCH);
    if search.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter))
    {
        panel.fit_wanted = true;
    }
}

/// Which markers are drawn, whatever their category.
/// What is shown, and at the end of the line the route through it.
fn filter_chips(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    // A box does not go to the next line by itself; it would widen the list.
    let has_people = !map.model.people().is_empty();
    let is_one_line = !has_people || ui.available_width() >= ONE_LINE;
    ui.horizontal_wrapped(|ui| {
        toggle(ui, &mut panel.only_missing, Icon::Flag, "Missing").explained(&hints::MISSING_ONLY);
        if map.model.progress.story.is_some()
        {
            toggle(ui, &mut panel.only_now, Icon::Clock, "Can do now").explained(&hints::CAN_DO_NOW);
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
        action = route_choice(ui, panel, map);
    });
    if !is_one_line
    {
        ui.horizontal(|ui| {
            let are_three = !map.model.characters().is_empty();
            if are_three
            {
                let spacing = ui.spacing_mut();
                spacing.item_spacing.x = 4.0;
                spacing.button_padding.x = 8.0;
                spacing.icon_spacing = 2.0;
            }
            let gap = ui.spacing().item_spacing.x;
            let room = ui.available_width();
            // Of three each gets as much as its words need when nothing is picked.
            let [region, person, character] = if are_three { THREE_BOXES.map(|share| return share * (room - gap * 2.0)) } else { [(room - gap) / 2.0; 3] };
            region_choice(ui, panel, map, region);
            person_choice(ui, panel, map, person);
            character_choice(ui, panel, map, character);
        });
    }
    return action;
}

/// Plan a route, or take the planned one off the map.
fn route_choice(ui: &mut egui::Ui, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    if panel.is_planning()
    {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let turning = ui.add(egui::Spinner::new().size(14.0));
            let words = ui.label(theme::muted(ui, "Planning..."));
            turning.union(words).explained(hints::PLANNING.now(""));
        });
        return None;
    }
    if panel.start_asked
    {
        let button = labeled_button(ui, Icon::Remove, "Cancel route", Weight::Plain).explained(&hints::CANCEL_ROUTE);
        return button.clicked().then_some(MapAction::DropAskedRoute);
    }
    if panel.route.is_none()
    {
        return map.can_place_markers().then(|| return route_button(ui, map)).flatten();
    }
    let button = labeled_button(ui, Icon::Remove, "Remove route", Weight::Plain).explained(&hints::REMOVE_ROUTE);
    return button.clicked().then_some(MapAction::EndRoute);
}

/// Which name is picked in a box that may be too narrow for it.
fn picked_in_words(picked: Option<&String>) -> String
{
    return picked.map_or_else(String::new, |name| return format!("Only {name} is let through"));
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
    let chosen = picker.show(ui, &mut panel.region, &regions);
    chosen.explained(hints::REGION.now(picked_in_words(panel.region.as_ref())));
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
    let picker = NamePicker { id: "map_person", width, any: "Any giver", before: "From " };
    let shown = picker.show(ui, &mut panel.person, &people);
    shown.explained(hints::PERSON.now(picked_in_words(panel.person.as_ref())));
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
    let picker = NamePicker { id: "map_character", width, any: "As anyone", before: "As " };
    let chosen = picker.show(ui, &mut panel.character, &characters);
    chosen.explained(hints::CHARACTER.now(picked_in_words(panel.character.as_ref())));
}

/// Who of the people one plays is not on the map. The button at its right edge goes to
/// the others.
fn unplaced_people(ui: &mut egui::Ui, map: &ShownMap)
{
    let unplaced = map.model.unplaced_players();
    if !unplaced.is_empty()
    {
        ui.label(theme::muted(ui, format!("The save has no place for {}", unplaced.join(" and ")))).explained(&hints::UNPLACED_PEOPLE);
    }
}

/// Plan a route through what is shown and missing.
fn route_button(ui: &mut egui::Ui, map: &ShownMap) -> Option<MapAction>
{
    let button = labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain);
    // Where nobody is known to be, the map asks where to start.
    if let [] | [_] = map.model.players.as_slice()
    {
        return button.explained(&hints::PLAN_ROUTE).clicked().then_some(MapAction::PlanRoute(None));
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
                let text = format!("From {name}");
                let from = ui.add(egui::Button::new(text.as_str()).frame(false).min_size(egui::vec2(0.0, 28.0)));
                if from.explained(hints::ROUTE_FROM.named(text)).clicked()
                {
                    action = Some(MapAction::PlanRoute(Some(player.world)));
                }
            }
        });
    });
    if !ui.memory(|memory| return memory.is_popup_open(menu))
    {
        button.explained(&hints::PLAN_ROUTE);
    }
    return action;
}

/// Which list stands below, and at the end of the line the buttons for all categories
/// where those are listed.
fn listing_choice(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, categories: &ListedCategories<'_>, is_picking: bool)
{
    let shown = map.model.markers.iter().filter(|marker| return panel.shows(map, marker)).count();
    let pins = panel.pins.pins().len();
    let hidden = hidden_markers(panel, map).len();
    let stops = panel.route.as_ref().map(|route| return route.stops().len());
    // In a narrow list only the chosen one tells its number: the buttons need the room.
    let is_wide = ui.available_width() >= ALL_COUNTS_ROOM;
    let chosen = panel.listing;
    let told = |listing: MapListing| return is_wide || chosen == listing;
    let line = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if stops.is_some()
        {
            choice(ui, &mut panel.listing, MapListing::Stops, "Stops", stops).explained(&hints::LIST_STOPS);
        }
        let mut listed = Chip::new("Categories", panel.listing == MapListing::Categories);
        if told(MapListing::Categories)
        {
            listed = listed.count(categories.counted(panel));
        }
        let listed = listed.show(ui);
        if listed.explained(&hints::LIST_CATEGORIES).clicked()
        {
            panel.listing = MapListing::Categories;
        }
        choice(ui, &mut panel.listing, MapListing::Markers, "Markers", Some(shown).filter(|_| return told(MapListing::Markers))).explained(&hints::LIST_MARKERS);
        if !map.model.venues.is_empty()
        {
            let places = listed_venues(panel, map).len();
            choice(ui, &mut panel.listing, MapListing::Places, "Places", Some(places).filter(|_| return told(MapListing::Places))).explained(&super::super::hints::venues::LIST_VENUES);
        }
        let mut last = choice(ui, &mut panel.listing, MapListing::Pins, "Pins", Some(pins).filter(|pins| return *pins > 0 || told(MapListing::Pins))).explained(&hints::LIST_PINS);
        // Things are hidden on their cards; until then there is nothing to list.
        if hidden > 0 || panel.listing == MapListing::Hidden
        {
            last = choice(ui, &mut panel.listing, MapListing::Hidden, "Hidden", Some(hidden)).explained(&hints::LIST_HIDDEN);
        }
        return last.rect;
    });
    if is_picking || panel.listing != MapListing::Categories
    {
        return;
    }
    let edge = ui.max_rect().right();
    let room = egui::Rect::from_center_size(
        egui::pos2(edge - tools_width(panel, map) / 2.0, line.inner.center().y),
        vec2(tools_width(panel, map), ICON_BUTTON_SIDE),
    );
    let to_the_right = egui::Layout::right_to_left(egui::Align::Center);
    if room.left() >= line.inner.right() + 4.0
    {
        // Beside the line, which is as high: nothing below moves for it.
        category_tools(&mut ui.new_child(egui::UiBuilder::new().max_rect(room).layout(to_the_right)), panel, map, categories);
        return;
    }
    ui.allocate_ui_with_layout(vec2(ui.available_width(), ICON_BUTTON_SIDE), to_the_right, |ui| category_tools(ui, panel, map, categories));
}

#[cfg(test)]
mod tests;
