//! The card of the selected marker, over the top right corner of the map.

use std::path::Path;
use eframe::egui::{self, pos2};
use super::MapAction;
use super::canvas::{own_part, mark_of};
use super::place::Place;
use super::super::state_marks::{availability_color, mark_icon, marker_color, state_color, state_word};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::{MapMarker, MarkerState};

const CARD_WIDTH: f32 = 280.0;
const CARD_MARGIN: f32 = 12.0;

/// The room of the zoom buttons below the card.
const BUTTONS_ROOM: f32 = 140.0;

/// In a very low window the card goes over them and not out of use.
const LEAST_HEIGHT: f32 = 160.0;
/// The part of the map's height the items of one place may take before they scroll.
const ITEMS_SHARE: f32 = 0.5;

/// What the card needs beside the map.
pub(super) struct CardFacts<'a>
{
    pub(super) game_root: &'a Path,
    /// What the user asked the item to be in the save, not written yet.
    pub(super) wanted: Option<bool>,
    /// The user's note on the item; empty without one.
    pub(super) note: &'a str,
    /// Keeps the note of one item out of the undo of another.
    pub(super) edition: u32,
}

pub(super) fn marker_card(
    ui: &egui::Ui,
    canvas: egui::Rect,
    map: &ShownMap,
    marker: &MapMarker,
    card: &CardFacts<'_>,
) -> Option<MapAction>
{
    let corner = pos2(canvas.right() - CARD_MARGIN, canvas.top() + CARD_MARGIN);
    let height = (canvas.height() - CARD_MARGIN - BUTTONS_ROOM).max(LEAST_HEIGHT);
    let area = egui::Area::new(egui::Id::new("map_marker_card")).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner);
    let shown = area.show(ui.ctx(), |ui| {
        let frame = egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            let rows = egui::ScrollArea::vertical().id_salt("map_card_rows").max_height(height);
            return rows.show(ui, |ui| return card_rows(ui, canvas, map, marker, card)).inner;
        });
        return frame.inner;
    });
    return shown.inner;
}

fn card_rows(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    map: &ShownMap,
    marker: &MapMarker,
    card: &CardFacts<'_>,
) -> Option<MapAction>
{
    let CardFacts { game_root, wanted, note, edition } = *card;
    let mut action = None;
    let place = Place::of(map, marker);
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(egui::RichText::new(place.name(marker)).heading()).wrap());
    });
    if place.is_shared()
    {
        ui.label(place.summary());
        action = place_items(ui, map, &place, marker, canvas.height() * ITEMS_SHARE);
        ui.separator();
        ui.add(egui::Label::new(egui::RichText::new(&marker.item_name).strong()).wrap());
    }
    ui.horizontal(|ui| {
        ui.label(map.category_name(&marker.category));
        ui.colored_label(state_color(marker.state), state_word(marker.state));
    });
    if let Some(standing) = marker.standing.as_ref().filter(|standing| return standing.hint().is_some())
    {
        let color = availability_color(&standing.availability).unwrap_or(ui.visuals().text_color());
        ui.add(egui::Label::new(egui::RichText::new(standing.in_words()).color(color)).wrap());
    }
    match marker.world
    {
        Some([x, y]) => ui.monospace(format!("{x:.1}, {y:.1}")).on_hover_text("Position in the game world"),
        None => ui.weak("The game's files give no position for it."),
    };
    if let Some(area) = &marker.area
    {
        ui.label(area);
    }
    // A mark counts only where the save knows items one by one.
    if let Some(reason) = map.count_only_reason(&marker.category)
    {
        ui.weak(format!("Not known one by one: {reason}."));
    }
    else if marker.state == MarkerState::Unknown
    {
        ui.weak("The save does not record this item. You can mark it yourself:");
        ui.horizontal(|ui| {
            if ui.button("Done").clicked()
            {
                action = Some(MapAction::MarkSelected(true));
            }
            if ui.button("Missing").clicked()
            {
                action = Some(MapAction::MarkSelected(false));
            }
        });
    }
    else if let Some(clicked) = mark_in_save(ui, map, marker, wanted)
    {
        action = Some(clicked);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Find in save").on_hover_text("Open the save editor on this item's record").clicked()
        {
            action = Some(MapAction::EditSelected);
        }
        if ui.button("Copy link").on_hover_text("The command that opens the map on this marker").clicked()
        {
            ui.ctx().copy_text(marker_command(game_root, map, marker));
        }
        if let Some(world) = marker.world.filter(|_| return map.can_place_markers())
            && ui.button("Route from here").on_hover_text("Through every shown marker that is missing").clicked()
        {
            action = Some(MapAction::PlanRoute(world));
        }
        if ui.button("Close").clicked()
        {
            action = Some(MapAction::Deselect);
        }
    });
    if let Some(written) = note_field(ui, marker, note, edition)
    {
        action = Some(MapAction::NoteSelected(written));
    }
    return action;
}

/// The user's note on the item, or the button that starts one. Returns the
/// note when it was changed.
fn note_field(ui: &mut egui::Ui, marker: &MapMarker, note: &str, edition: u32) -> Option<String>
{
    let id = egui::Id::new(("map_item_note", edition, &marker.category, &marker.item_id));
    let is_open = !note.is_empty() || ui.data(|data| return data.get_temp::<bool>(id)).unwrap_or(false);
    if !is_open
    {
        if ui.button("Add a note").clicked()
        {
            ui.data_mut(|data| data.insert_temp(id, true));
            ui.memory_mut(|memory| memory.request_focus(id.with("text")));
        }
        return None;
    }
    // It stays open while the text in it is replaced.
    ui.data_mut(|data| data.insert_temp(id, true));
    let mut written = note.to_string();
    let field = egui::TextEdit::multiline(&mut written)
        .id(id.with("text"))
        .desired_rows(2)
        .desired_width(f32::INFINITY)
        .hint_text("Your note");
    return ui.add(field).changed().then_some(written);
}

/// The button that marks the item in the save, or why there is none.
fn mark_in_save(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, wanted: Option<bool>) -> Option<MapAction>
{
    if let Some(reason) = map.model.unmarkable.get(&(marker.category.clone(), marker.item_id.clone()))
    {
        ui.weak(format!("It cannot be marked in the save: {reason}."));
        return None;
    }
    if let Some(done) = wanted
    {
        let text = if done { "To be marked done in the save" } else { "To be marked not done in the save" };
        ui.colored_label(ui.visuals().selection.bg_fill, text);
        return ui.button("Take it back").clicked().then_some(MapAction::WantSelected(!done));
    }
    let done = marker.state != MarkerState::Done;
    let text = if done { "Mark done in the save" } else { "Mark not done in the save" };
    return ui.button(text).clicked().then_some(MapAction::WantSelected(done));
}

/// Everything at the place of the selected item; clicking one selects it.
fn place_items(
    ui: &mut egui::Ui,
    map: &ShownMap,
    place: &Place<'_>,
    selected: &MapMarker,
    height: f32,
) -> Option<MapAction>
{
    let mut action = None;
    let name = place.name(selected);
    let is_of_one_category = place.is_of_one_category();
    egui::ScrollArea::vertical().id_salt("map_place_items").max_height(height).show(ui, |ui| {
        for (index, item) in &place.items
        {
            ui.horizontal(|ui| {
                mark_icon(ui, mark_of(map, item), marker_color(item));
                let text = own_part(&item.item_name, name);
                let text = if is_of_one_category
                {
                    text.to_string()
                }
                else
                {
                    format!("{text} ({})", map.category_name(&item.category))
                };
                let is_selected = std::ptr::eq(*item, selected);
                if ui.add(egui::SelectableLabel::new(is_selected, text)).clicked()
                {
                    action = Some(MapAction::Select(*index));
                }
            });
        }
    });
    return action;
}

/// The command that opens this marker again: in this game, and in this save
/// when the user picked it.
fn marker_command(game_root: &Path, map: &ShownMap, marker: &MapMarker) -> String
{
    let save = if map.save.is_picked { format!(" {}", quoted(&map.save.path.display().to_string())) } else { String::new() };
    return format!(
        "sa-mod-manager map{save} --install {} --marker {} --open",
        quoted(&game_root.display().to_string()),
        quoted(&format!("{}:{}:{}", marker.package, marker.category, marker.item_id)),
    );
}

/// One argument as PowerShell and Bash read it back unchanged. Between single
/// quotes both leave everything alone, `$` too; they differ only on how a
/// single quote itself is written there, so text with one is put between
/// double quotes. When that text also has a `$` or a backtick, PowerShell's way
/// is used.
fn quoted(text: &str) -> String
{
    if !text.contains('\'')
    {
        return format!("'{text}'");
    }
    if text.contains(['$', '`', '"'])
    {
        return format!("'{}'", text.replace('\'', "''"));
    }
    return format!("\"{text}\"");
}

#[cfg(test)]
mod tests;
