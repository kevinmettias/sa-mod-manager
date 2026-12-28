//! What can be done with the item of a card, in one line: the way there, and small buttons
//! for the rest, so that the card covers as little of the map as it can.

use eframe::egui::{self, Id};
use super::{CardFacts, OnRoute, is_marked_beside, is_way_offered, mark_in_save, marker_command, refusal};
use super::super::MapAction;
use super::super::place::Place;
use super::super::super::chips::noted_row;
use super::super::super::compact_text::as_sentence;
use super::super::super::icons::{Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::super::super::theme;
use super::super::super::super::window::{CardMenu, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::pins::Hiding;

/// How wide the menus of the card are.
const MENU_WIDTH: f32 = 230.0;

/// The way there, and at the end of the line a route from there, the note, how the item is
/// drawn, and what is asked for only now and then.
pub(super) fn tools(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, place: &Place<'_>, card: &CardFacts<'_>) -> Option<MapAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        if is_marked_beside(map, marker, card)
        {
            action = mark_in_save(ui, map, marker, (card.wanted, card.refused));
        }
        if is_way_offered(map, marker, card)
        {
            let hint = match card.on_route
            {
                OnRoute::Elsewhere => "Go there first, and on with the route from there",
                _ => "Show the way from where the game goes on",
            };
            if labeled_button(ui, Icon::Locate, "Take me there", Weight::Main).on_hover_text(hint).clicked()
            {
                action = Some(MapAction::GoThere(MarkerKey::of(marker)));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            action = more_menu(ui, map, marker, card).or(action.take());
            if marker.world.is_some()
            {
                action = hiding_menu(ui, marker, place, card.hiding).or(action.take());
            }
            note_button(ui, marker, card);
            if let Some(world) = marker.world.filter(|_| return map.can_place_markers())
                && icon_button(ui, Icon::Route, "Start a route here, through every shown marker that is missing").clicked()
            {
                action = Some(MapAction::PlanRoute(Some(world)));
            }
        });
    });
    return action;
}

/// A small button with a menu below it, which closes as the menu wants.
fn menu(ui: &mut egui::Ui, (menu, icon, name, is_on): (CardMenu, Icon, &str, bool), closes: egui::PopupCloseBehavior, rows: impl FnOnce(&mut egui::Ui))
{
    let id = menu.id();
    let is_open = ui.memory(|memory| return memory.is_popup_open(id));
    let button = icon_toggle(ui, icon, name, is_on || is_open);
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(id));
    }
    egui::popup_below_widget(ui, id, &button, closes, |ui| {
        ui.set_width(MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 1.0;
        rows(ui);
    });
}

/// How the item is drawn on the map: as it is, faded, or not at all. At a place with
/// several items all of them can be hidden at once.
fn hiding_menu(ui: &mut egui::Ui, marker: &MapMarker, place: &Place<'_>, hiding: Option<Hiding>) -> Option<MapAction>
{
    let whole = Id::new("map_hide_whole_place");
    let mut is_whole = place.is_shared() && ui.data(|data| return data.get_temp::<bool>(whole)).unwrap_or(false);
    let mut chosen = hiding;
    let icon = if hiding.is_some() { Icon::EyeOff } else { Icon::Eye };
    let button = (CardMenu::Hiding, icon, "How it is drawn on the map", hiding.is_some());
    menu(ui, button, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        let ways = [
            (None, "Shown", "", "It is drawn as it is"),
            (Some(Hiding::Faded), "Faded", "H", "It can be seen through, and still be clicked"),
            (Some(Hiding::Invisible), "Invisible", "Shift+H", "It is not drawn. The list Hidden brings it back"),
        ];
        for (way, name, key, hint) in ways
        {
            if noted_row(ui, name, key, hiding == way).on_hover_text(hint).clicked()
            {
                chosen = way;
                ui.memory_mut(|memory| memory.close_popup());
            }
        }
        if place.is_shared()
        {
            ui.add_space(4.0);
            let text = format!("All {} items at this place", place.items.len());
            if ui.checkbox(&mut is_whole, text).on_hover_text("Hide or show everything here together").changed()
            {
                ui.data_mut(|data| data.insert_temp(whole, is_whole));
            }
        }
    });
    if chosen == hiding
    {
        return None;
    }
    let keys = if is_whole { place.items.iter().map(|(_, item)| return MarkerKey::of(item)).collect() } else { vec![MarkerKey::of(marker)] };
    return Some(MapAction::Hide(keys, chosen));
}

/// What is asked for only now and then, and why the save cannot be changed here.
fn more_menu(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, card: &CardFacts<'_>) -> Option<MapAction>
{
    let mut action = None;
    menu(ui, (CardMenu::More, Icon::More, "More", false), egui::PopupCloseBehavior::CloseOnClick, |ui| {
        if noted_row(ui, "Find it in the save editor", "", false).clicked()
        {
            action = Some(MapAction::EditSelected);
        }
        if let Some([x, y]) = marker.world
        {
            let position = format!("{x:.0}, {y:.0}");
            if noted_row(ui, "Copy its position", &position, false).clicked()
            {
                ui.ctx().copy_text(position);
            }
        }
        if noted_row(ui, "Copy the command for it", "", false).on_hover_text("A line for a terminal that opens the map on this marker").clicked()
        {
            ui.ctx().copy_text(marker_command(card.game_root, map, marker));
        }
        let is_known = map.count_only_reason(&marker.category).is_none() && card.by_hand.is_none();
        if let Some(reason) = refusal(map, marker, card.refused).filter(|_| return is_known)
        {
            ui.separator();
            // The rows fill the whole width, which would pull these words apart.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(9, 2)).show(ui, |ui| {
                    ui.add(egui::Label::new(theme::muted(ui, as_sentence(&format!("It cannot be marked in the save: {reason}")))).wrap());
                });
            });
        }
    });
    return action;
}

fn id_of_note(marker: &MapMarker, edition: u32) -> Id
{
    return Id::new(("map_item_note", edition, &marker.category, &marker.item_id));
}

fn is_note_open(ui: &egui::Ui, id: Id, note: &str) -> bool
{
    return !note.is_empty() || ui.data(|data| return data.get_temp::<bool>(id)).unwrap_or(false);
}

/// Begins a note, goes on with the one there is, or puts an empty field away.
fn note_button(ui: &mut egui::Ui, marker: &MapMarker, card: &CardFacts<'_>)
{
    let id = id_of_note(marker, card.edition);
    let is_open = is_note_open(ui, id, card.note);
    if icon_toggle(ui, Icon::Edit, if card.note.is_empty() { "Add a note" } else { "Change your note" }, is_open).clicked()
    {
        let is_wanted = !is_open || !card.note.is_empty();
        ui.data_mut(|data| data.insert_temp(id, is_wanted));
        if is_wanted
        {
            ui.memory_mut(|memory| memory.request_focus(id.with("text")));
        }
    }
}

/// The user's note on the item, where there is one or one was begun. Returns the note when
/// it was changed.
pub(super) fn note_field(ui: &mut egui::Ui, marker: &MapMarker, note: &str, edition: u32) -> Option<String>
{
    let id = id_of_note(marker, edition);
    let is_open = is_note_open(ui, id, note);
    if !is_open
    {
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
