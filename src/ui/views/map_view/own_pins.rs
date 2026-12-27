//! The user's own pins: on the map, in the sidebar, and the card in which a pin
//! is named, described, done with or taken away.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use super::MapAction;
use super::super::super::san_andreas_mod_ui::{PinBoard, ShownMap};
use crate::capabilities::world_map::pins::MapPin;

const PIN_COLOR: Color32 = Color32::from_rgb(190, 140, 250);
const PIN_OUTLINE: Color32 = Color32::from_rgb(20, 22, 28);

/// Half the width of a pin's head.
const PIN_HEAD: f32 = 7.0;

/// How far beside a pin's head the pointer still finds it.
const PIN_REACH: f32 = 3.0;

const CARD_WIDTH: f32 = 280.0;
const CARD_MARGIN: f32 = 12.0;

/// The room the pins take in the sidebar before they scroll.
const LIST_HEIGHT: f32 = 150.0;

/// The middle of the head of a pin whose point is at `place`.
fn head_of(place: Pos2) -> Pos2
{
    return pos2(place.x, place.y - PIN_HEAD * 2.2);
}

fn on_screen(map: &ShownMap, pin: &MapPin, placed: Rect) -> Option<Pos2>
{
    return map.place_of(pin.world).map(|point| return placed.lerp_inside(point.to_vec2()));
}

pub(super) fn draw_pins(painter: &egui::Painter, map: &ShownMap, board: &PinBoard, placed: Rect)
{
    for pin in board.pins()
    {
        let Some(place) = on_screen(map, pin, placed) else
        {
            continue;
        };
        let head = head_of(place);
        let color = if pin.is_done { PIN_COLOR.gamma_multiply(0.45) } else { PIN_COLOR };
        let outline = Stroke::new(1.5_f32, PIN_OUTLINE);
        let point = vec![place, pos2(head.x - PIN_HEAD * 0.8, head.y + PIN_HEAD * 0.5), pos2(head.x + PIN_HEAD * 0.8, head.y + PIN_HEAD * 0.5)];
        painter.add(egui::Shape::convex_polygon(point, color, outline));
        painter.circle(head, PIN_HEAD, color, outline);
        painter.circle_filled(head, PIN_HEAD * 0.4, Color32::WHITE);
        if board.selected == Some(pin.id)
        {
            painter.circle_stroke(head, PIN_HEAD + 4.0, Stroke::new(2.5_f32, Color32::WHITE));
        }
    }
}

/// The pin under the pointer.
pub(super) fn pin_at<'b>(map: &ShownMap, board: &'b PinBoard, placed: Rect, pointer: Pos2) -> Option<&'b MapPin>
{
    return board.pins().iter().rev().find(|pin| {
        return on_screen(map, pin, placed)
            .is_some_and(|place| return head_of(place).distance(pointer) <= PIN_HEAD + PIN_REACH);
    });
}

/// The pins in the sidebar; clicking one goes to it.
pub(super) fn pin_list(ui: &mut egui::Ui, board: &PinBoard) -> Option<MapAction>
{
    let mut action = None;
    let title = format!("Your pins ({})", board.pins().len());
    let folded = egui::CollapsingHeader::new(title).id_salt("map_own_pins").show(ui, |ui| {
        if let Some(problem) = board.problem()
        {
            ui.colored_label(ui.visuals().warn_fg_color, format!("They cannot be read: {problem}"));
        }
        else if board.pins().is_empty()
        {
            ui.weak("Right-click the map to set one.");
        }
        egui::ScrollArea::vertical().id_salt("map_pin_rows").max_height(LIST_HEIGHT).show(ui, |ui| {
            for pin in board.pins()
            {
                let name = if pin.name.trim().is_empty() { "Pin without a name" } else { pin.name.as_str() };
                let name = egui::RichText::new(name);
                let name = if pin.is_done { name.weak().strikethrough() } else { name };
                let hint = if pin.note.is_empty() { "Show it on the map" } else { pin.note.as_str() };
                if ui.selectable_label(board.selected == Some(pin.id), name).on_hover_text(hint).clicked()
                {
                    action = Some(MapAction::GoToPin(pin.id));
                }
            }
        });
    });
    folded.header_response.on_hover_text("Places you marked yourself. They are kept for this game, whatever the save.");
    return action;
}

/// `edition` keeps the text of one pin out of the undo of another.
pub(super) fn pin_card(ui: &egui::Ui, canvas: Rect, map: &ShownMap, pin: &MapPin, edition: u32) -> Option<MapAction>
{
    let mut action = None;
    let corner = pos2(canvas.right() - CARD_MARGIN, canvas.top() + CARD_MARGIN);
    egui::Area::new(egui::Id::new("map_pin_card")).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            let mut changed = pin.clone();
            let name = egui::TextEdit::singleline(&mut changed.name)
                .id_salt(("map_pin_name", edition, pin.id))
                .font(FontId::proportional(18.0))
                .desired_width(f32::INFINITY)
                .hint_text("Name");
            ui.add(name);
            let [x, y] = pin.world;
            let area = map.model.district_at(pin.world);
            ui.weak(match area
            {
                Some(area) => format!("{area}, {x:.0}, {y:.0}"),
                None => format!("{x:.0}, {y:.0}"),
            });
            ui.add(
                egui::TextEdit::multiline(&mut changed.note)
                    .id_salt(("map_pin_note", edition, pin.id))
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Note"),
            );
            ui.horizontal(|ui| {
                ui.checkbox(&mut changed.is_done, "Done");
                if ui.button("Remove").clicked()
                {
                    action = Some(MapAction::RemovePin(pin.id));
                }
                if ui.button("Route from here").clicked()
                {
                    action = Some(MapAction::PlanRoute(pin.world));
                }
                if ui.button("Close").clicked()
                {
                    action = Some(MapAction::Deselect);
                }
            });
            if action.is_none() && changed != *pin
            {
                action = Some(MapAction::ChangePin(changed));
            }
        });
    });
    return action;
}

/// The hint over a pin: its name and its note.
pub(super) fn pin_text(pin: &MapPin) -> String
{
    return if pin.note.is_empty() { pin.name.clone() } else { format!("{}\n{}", pin.name, pin.note) };
}

/// The menu of a right click on the map.
pub(super) fn place_menu(ui: &mut egui::Ui, place: [f64; 2]) -> Option<MapAction>
{
    let mut action = None;
    let [x, y] = place;
    let choices = [
        ("Set a pin here", MapAction::AddPin(place)),
        ("Route from here", MapAction::PlanRoute(place)),
        ("Copy the place", MapAction::CopyText(format!("{x:.1}, {y:.1}"))),
    ];
    for (text, chosen) in choices
    {
        if ui.button(text).clicked()
        {
            action = Some(chosen);
            ui.close_menu();
        }
    }
    ui.allocate_space(vec2(120.0, 0.0));
    return action;
}
