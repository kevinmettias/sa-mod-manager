//! What can be done with the item of a card, in one line: the way there, and small buttons
//! for the rest, so that the card covers as little of the map as it can.

use eframe::egui::{self, Id};
use super::{CardFacts, OnRoute, is_marked_beside, is_way_offered, mark_in_save, marker_command, refusal};
use super::super::MapAction;
use super::super::place::Place;
use super::super::super::chips::noted_row;
use super::super::super::compact_text::as_sentence;
use super::super::super::hint::{Explained, Said};
use super::super::super::hints::map_lists::{ROUTE_HERE, SEE_PLACE};
use super::super::super::hints::marker_card as hints;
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
            let now = match card.on_route
            {
                OnRoute::Elsewhere => "Your route goes there first, and on from there",
                _ => "The way begins where the game goes on",
            };
            if labeled_button(ui, Icon::Locate, "Take me there", Weight::Main).explained(hints::TAKE_ME_THERE.now(now)).clicked()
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
            if marker.world.is_some() && map.has_world() && icon_button(ui, Icon::Block, &SEE_PLACE).clicked()
            {
                action = Some(MapAction::SeePlace(MarkerKey::of(marker)));
            }
            if let Some(world) = marker.world.filter(|_| return map.can_place_markers())
                && icon_button(ui, Icon::Route, &ROUTE_HERE).clicked()
            {
                action = Some(MapAction::PlanRoute(Some(world)));
            }
        });
    });
    return action;
}

/// A small button with a menu below it, which closes as the menu wants.
fn menu(ui: &mut egui::Ui, (menu, icon, said, is_on): (CardMenu, Icon, Said<'_>, bool), closes: egui::PopupCloseBehavior, rows: impl FnOnce(&mut egui::Ui))
{
    let id = menu.id();
    let is_open = ui.memory(|memory| return memory.is_popup_open(id));
    let button = icon_toggle(ui, icon, said, is_on || is_open);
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
    let now = match hiding
    {
        None => "",
        Some(Hiding::Faded) => "It is faded",
        Some(Hiding::Invisible) => "It is invisible",
    };
    let button = (CardMenu::Hiding, icon, hints::HIDING.now(now), hiding.is_some());
    menu(ui, button, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        let ways = [(None, &hints::SHOWN), (Some(Hiding::Faded), &hints::FADED), (Some(Hiding::Invisible), &hints::INVISIBLE)];
        for (way, hint) in ways
        {
            if noted_row(ui, hint.name, hint.keys, hiding == way).explained(hint).clicked()
            {
                chosen = way;
                ui.memory_mut(|memory| memory.close_popup());
            }
        }
        if place.is_shared()
        {
            ui.add_space(4.0);
            let text = format!("All {} items at this place", place.items.len());
            if ui.checkbox(&mut is_whole, text.as_str()).explained(hints::ALL_HERE.named(text)).changed()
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
    menu(ui, (CardMenu::More, Icon::More, Said::from(&hints::MORE_MENU), false), egui::PopupCloseBehavior::CloseOnClick, |ui| {
        if noted_row(ui, "Find it in the save editor", "", false).explained(&hints::IN_EDITOR).clicked()
        {
            action = Some(MapAction::EditSelected);
        }
        if let Some([x, y]) = marker.world
        {
            let position = format!("{x:.0}, {y:.0}");
            if noted_row(ui, "Copy its position", &position, false).explained(&hints::COPY_POSITION).clicked()
            {
                ui.ctx().copy_text(position);
            }
        }
        if noted_row(ui, "Copy the command for it", "", false).explained(&hints::COPY_COMMAND).clicked()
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
                    let words = as_sentence(&format!("It cannot be marked in the save: {reason}"));
                    ui.add(egui::Label::new(theme::muted(ui, words)).wrap()).explained(&hints::CANNOT_MARK);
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
    let said = if card.note.is_empty() { Said::from(&hints::NOTE) } else { hints::NOTE.named("Change your note").now(card.note) };
    if icon_toggle(ui, Icon::Edit, said, is_open).clicked()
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
    return ui.add(field).explained(&hints::NOTE_FIELD).changed().then_some(written);
}
