//! The map's sidebar: search, the categories with their counts and marks, the
//! list of markers, and the calibration controls.

use eframe::egui::{self, UiBuilder, vec2};
use std::path::Path;
use super::MapAction;
use super::canvas::{player_text, symbol_of};
use super::keys::search_id;
use super::own_pins::pin_list;
use super::super::state_marks::{CategoryMark, COMES_LATER, legend_entry, mark_icon, marker_color, state_color, state_word};
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::world_map::MarkerState;
use crate::capabilities::world_map::own_files::own_map_path;

const ROW_HEIGHT: f32 = 22.0;

/// The room the counts need at the right of a category.
const COUNT_WIDTH: f32 = 84.0;

/// The part of the sidebar the categories may take before they scroll.
const CATEGORY_SHARE: f32 = 0.45;

/// The height above the controls that the filters and the markers need together.
const FILTERS_ROOM: f32 = 160.0;

/// The panel at the bottom of the sidebar.
const CONTROLS_PANEL: &str = "map_calibration";

/// The part the controls at the bottom may take before they scroll.
const CONTROLS_SHARE: f32 = 0.5;

/// What a user's own map file can hold, shown over its path.
const OWN_MAP_EXAMPLE: &str = r#"[picture]
file = "map.png"                 # a PNG or JPEG beside this file

[[layer]]
category = "letter-scraps"       # a checklist category
positions = [[100.0, -200.0]]  # one place for each item, in order

[[layer]]
category = "missions"            # or places by the items' ids
places = { "prologue" = [300.0, -400.0] }"#;

pub(super) fn map_sidebar(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    game_root: &Path,
) -> Option<MapAction>
{
    if map.model.markers.is_empty()
    {
        ui.strong("No markers");
        for note in map.model.notes()
        {
            ui.label(note.strip_prefix("No markers: ").unwrap_or(note));
        }
        ui.weak("The Completion tab still lists what this save has left to do.");
        ui.add_space(ROW_HEIGHT * 0.5);
        own_map_hint(ui, "You can add places or a picture of your own in", game_root);
        return None;
    }
    let mut action = None;
    // Opened in a low window, the controls scroll instead of leaving the
    // markers no room.
    let most = ui.available_height() * CONTROLS_SHARE;
    egui::TopBottomPanel::bottom(CONTROLS_PANEL).show_inside(ui, |ui| {
        // The panel offers the height of the frame before, so a section that
        // opens has to ask for the height it was drawn with.
        let height_id = ui.id().with("controls_height");
        let wanted = ui.data(|data| return data.get_temp::<f32>(height_id)).unwrap_or(ROW_HEIGHT);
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
    let search = ui.add(
        egui::TextEdit::singleline(&mut panel.search)
            .id(search_id())
            .desired_width(f32::INFINITY)
            .hint_text("Search markers"),
    );
    let search = search.on_hover_text("Names, districts and your notes. Enter shows all hits on the map.");
    if search.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter))
    {
        panel.fit_wanted = true;
    }
    if has_filters
    {
        marker_filters(ui, panel, map);
        for clicked in [player_line(ui, panel, map), route_line(ui, panel, map), pin_list(ui, &panel.pins)]
        {
            action = clicked.or(action.take());
        }
    }
    if let Some(clicked) = marker_list(ui, panel, map)
    {
        action = Some(clicked);
    }
    return action;
}

/// Where the player saved, and whether the list starts from there.
fn player_line(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    if map.model.players.is_empty()
    {
        return None;
    }
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        for (index, player) in map.model.players.iter().enumerate()
        {
            let text = match &player.name
            {
                Some(name) => format!("Where {name} is"),
                None if player.is_start => "Where the game goes on".to_string(),
                None => "Where you saved".to_string(),
            };
            if ui.small_button(text).on_hover_text(player_text(player)).clicked()
            {
                action = Some(MapAction::GoToPlayer(index));
            }
        }
        ui.checkbox(&mut panel.nearest_first, "Nearest first").on_hover_text("List the markers from there outwards");
    });
    return action;
}

/// Plan a route through what is shown and missing.
fn route_line(ui: &mut egui::Ui, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    if panel.route.is_some() || !map.can_place_markers()
    {
        return None;
    }
    let mut action = None;
    let hint = "The shortest way found through every marker that is shown, missing and can be done now. \
                Hide categories or search first to leave the others out. \
                Right-click the map to start from another place.";
    match map.model.players.as_slice()
    {
        [] =>
        {}
        [player] =>
        {
            if ui.small_button("Plan a route").on_hover_text(hint).clicked()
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

/// Which markers are shown: only the missing ones, and which categories.
fn marker_filters(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    let has_story = map.model.progress.story.is_some();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut panel.only_missing, "Only missing");
        if has_story
        {
            ui.checkbox(&mut panel.only_now, "Can do now").on_hover_text(
                "Only what is left and can be done at this point of the story. A marker with a ring is one whose time ends.",
            );
        }
        else
        {
            // Remembered from a package that told a story; nothing here could take it back.
            panel.only_now = false;
        }
    });
    ui.horizontal_wrapped(|ui| {
        for state in [MarkerState::Missing, MarkerState::Done, MarkerState::Unknown]
        {
            legend_entry(ui, state_color(state), state_word(state));
        }
        if has_story
        {
            legend_entry(ui, COMES_LATER, "later");
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Categories");
        if ui.small_button("Show all").clicked()
        {
            panel.hidden_categories.clear();
        }
        if ui.small_button("Hide all").clicked()
        {
            panel
                .hidden_categories
                .extend(map.model.layout.layers.iter().map(|layer| return layer.category.clone()));
        }
    });
    let most = ui.available_height() * CATEGORY_SHARE;
    egui::ScrollArea::vertical().id_salt("map_categories").max_height(most).min_scrolled_height(0.0).show(ui, |ui| {
        for (index, layer) in map.model.layout.layers.iter().enumerate()
        {
            category_row(ui, panel, map, &layer.category, CategoryMark::of_category(index));
        }
    });
    ui.separator();
}

/// A line of the sidebar that is clicked as a whole, and the room to fill it in.
fn clickable_row(ui: &mut egui::Ui, is_selected: bool) -> (egui::Response, egui::Ui)
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    if is_selected
    {
        ui.painter().rect_filled(row, 3.0, ui.visuals().selection.bg_fill);
    }
    else if response.hovered()
    {
        ui.painter().rect_filled(row, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let mut line = ui.new_child(
        UiBuilder::new()
            .max_rect(row.shrink2(vec2(4.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    line.style_mut().interaction.selectable_labels = false;
    return (response, line);
}

/// One category: click it to show or hide its markers.
fn category_row(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, category: &str, mark: CategoryMark)
{
    let Some(report) = map.model.progress.categories.iter().find(|report| return report.id == category) else
    {
        return;
    };
    let is_shown = !panel.hidden_categories.contains(category);
    let (response, mut line) = clickable_row(ui, false);
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, is_shown, &report.name);
    });
    if !is_shown
    {
        line.set_opacity(0.4);
    }
    let color = if report.done >= report.total && report.total > 0
    {
        state_color(MarkerState::Done)
    }
    else
    {
        state_color(MarkerState::Missing)
    };
    mark_icon(&mut line, mark, color);
    if let Some(symbol) = symbol_of(map, category)
    {
        line.weak(symbol);
    }
    let name = egui::RichText::new(&report.name).color(line.visuals().strong_text_color());
    let width = line.available_width() - COUNT_WIDTH;
    line.allocate_ui_with_layout(vec2(width, ROW_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(name).truncate());
    });
    line.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(format!("{} / {}", report.done, report.total));
    });
    let has_positions = map
        .model
        .markers
        .iter()
        .any(|marker| return marker.category == category && marker.world.is_some());
    // The name is cut off in a narrow sidebar.
    let mut hint = format!("{}\n{}", report.name, if is_shown { "Click to hide" } else { "Click to show" });
    if !has_positions
    {
        hint.push_str(
            "\nThe game's files give no positions for these, so they are listed but not on the map. \
             Your own map file can add them: see the notes below the list.",
        );
    }
    if let Some(reason) = &report.unknown_reason
    {
        hint.push_str(&format!("\nNot known one by one: {reason}."));
    }
    if response.on_hover_text(hint).clicked() && !panel.hidden_categories.remove(category)
    {
        panel.hidden_categories.insert(category.to_string());
    }
}

/// The markers the filters let through; clicking one goes to it.
fn marker_list(ui: &mut egui::Ui, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    let mut listed: Vec<usize> = map
        .model
        .markers
        .iter()
        .enumerate()
        .filter(|(_, marker)| return panel.shows(marker))
        .map(|(index, _)| return index)
        .collect();
    let distance = |index: &usize| {
        let marker = map.model.markers.get(*index)?;
        return map.distance(marker);
    };
    if panel.nearest_first
    {
        listed.sort_by_cached_key(|index| {
            // A marker without a place comes last.
            let distance = distance(index).unwrap_or(f64::MAX);
            return (OrderedDistance(distance), *index);
        });
    }
    ui.strong(format!("Markers ({})", listed.len()));
    if listed.is_empty()
    {
        ui.weak("No marker fits the search and the filters.");
        return None;
    }
    egui::ScrollArea::vertical()
        .id_salt("map_markers")
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .show_rows(ui, ROW_HEIGHT, listed.len(), |ui, rows| {
            for index in listed.get(rows).unwrap_or_default()
            {
                let Some(marker) = map.model.markers.get(*index) else
                {
                    continue;
                };
                let layer = map
                    .model
                    .layout
                    .layers
                    .iter()
                    .position(|layer| return layer.category == marker.category)
                    .unwrap_or(0);
                let is_selected = panel.selected.as_ref().is_some_and(|key| return key.is(marker));
                let (response, mut line) = clickable_row(ui, is_selected);
                response.widget_info(|| {
                    return egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        is_selected,
                        &marker.item_name,
                    );
                });
                mark_icon(&mut line, CategoryMark::of_category(layer), marker_color(marker));
                let name = match &marker.area
                {
                    Some(area) => format!("{} \u{b7} {area}", marker.item_name),
                    None => marker.item_name.clone(),
                };
                let text = egui::RichText::new(name);
                let text = if marker.world.is_some() { text } else { text.weak() };
                line.add(egui::Label::new(text).truncate());
                let mut hint =
                    format!("{}\n{} - {}", marker.item_name, map.category_name(&marker.category), state_word(marker.state));
                if let Some(area) = &marker.area
                {
                    hint.push_str(&format!("\n{area}"));
                }
                if let Some(distance) = distance(index)
                {
                    hint.push_str(&format!("\n{distance:.0} away from where you saved"));
                }
                if let Some(standing) = marker.standing.as_ref().filter(|standing| return standing.hint().is_some())
                {
                    hint.push_str(&format!("\n{}", standing.in_words()));
                }
                if response.on_hover_text(hint).clicked()
                {
                    action = Some(MapAction::GoTo(*index));
                }
            }
        });
    return action;
}

/// A distance that lists can be sorted by.
#[derive(PartialEq)]
struct OrderedDistance(f64);

impl Eq for OrderedDistance {}

impl PartialOrd for OrderedDistance
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering>
    {
        return Some(self.cmp(other));
    }
}

impl Ord for OrderedDistance
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering
    {
        return self.0.total_cmp(&other.0);
    }
}

/// What the map lacks and why, and how the user can supply it.
fn map_notes(ui: &mut egui::Ui, map: &ShownMap, game_root: &Path)
{
    let notes = map.model.notes();
    let title = match notes.len()
    {
        0 => "Your own picture or places".to_string(),
        1 => "1 note about this map".to_string(),
        count => format!("{count} notes about this map"),
    };
    egui::CollapsingHeader::new(title).id_salt("map_notes").show(ui, |ui| {
        for note in notes
        {
            ui.label(note);
        }
        own_map_hint(ui, "A picture or places of your own go in", game_root);
    });
}

fn own_map_hint(ui: &mut egui::Ui, lead: &str, game_root: &Path)
{
    ui.weak(lead);
    ui.add(egui::Label::new(egui::RichText::new(own_map_path(game_root).display().to_string()).monospace()).wrap())
        .on_hover_ui(|ui| {
            ui.monospace(OWN_MAP_EXAMPLE);
        });
    ui.weak("Then press Reload.");
}

/// Placing the map by hand, for a game whose package has no scale or whose
/// files a mod moved.
fn calibration_controls(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    game_root: &Path,
) -> Option<MapAction>
{
    if let Some(reason) = map.model.layout.transform.uncalibrated_reason()
    {
        ui.label(format!("The markers cannot be placed yet: {reason}."));
    }
    let mut action = None;
    let is_open = (panel.calibrating || !map.can_place_markers()).then_some(true);
    egui::CollapsingHeader::new("Markers in the wrong place?").open(is_open).show(ui, |ui| {
        let pairs = map.placed_pairs(game_root).len();
        ui.label(
            "Pick a marker in the list, then click where it belongs on the map. Two markers far \
             apart are enough. This changes only your view.",
        );
        ui.horizontal(|ui| {
            let text = if panel.calibrating { "Stop placing" } else { "Place markers" };
            if ui.button(text).clicked()
            {
                panel.calibrating = !panel.calibrating;
                panel.notice = None;
            }
            if ui.add_enabled(pairs > 0, egui::Button::new("Undo my changes")).clicked()
            {
                action = Some(MapAction::ClearCalibration);
            }
        });
        ui.weak(match pairs
        {
            0 => "You placed no marker yet.".to_string(),
            1 => "You placed 1 marker; one more is needed.".to_string(),
            count => format!("You placed {count} markers."),
        });
    });
    return action;
}

#[cfg(test)]
mod tests;
