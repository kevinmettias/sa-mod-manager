//! The user's own pins: on the map, in the sidebar, and the card in which a pin
//! is named, described, done with or taken away.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use crate::views::switch::switch_line;
use super::MapAction;
use super::card_beside::said_beside;
use super::category_list::shortened_line;
use super::floating_windows::PIN_CARD;
use super::marker_card::{CARD_MARGIN, CARD_WIDTH, card_head};
use super::marker_list::ROW_HEIGHT;
use super::super::cards::floating_frame;
use super::super::hint::Explained;
use super::super::hints::map_lists as hints;
use super::super::hints::marker_card;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::super::theme::{self, colors};
use super::place::Place;
use super::super::super::window::{MarkerKey, PinBoard, ShownMap};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::pins::{Hiding, MapPin};

const PIN_COLOR: Color32 = Color32::from_rgb(190, 140, 250);
const PIN_OUTLINE: Color32 = Color32::from_rgb(20, 22, 28);

/// Half the width of a pin's head.
const PIN_HEAD: f32 = 7.0;

/// How far beside a pin's head the pointer still finds it.
const PIN_REACH: f32 = 3.0;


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
    draw_pins_where(painter, board, |pin| return on_screen(map, pin, placed));
}

/// The same where `on_screen` says at which point of the screen a pin stands.
pub(super) fn draw_pins_where(painter: &egui::Painter, board: &PinBoard, on_screen: impl Fn(&MapPin) -> Option<Pos2>)
{
    for pin in board.pins()
    {
        let Some(place) = on_screen(pin) else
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
    return pin_at_where(board, pointer, |pin| return on_screen(map, pin, placed));
}

pub(super) fn pin_at_where(board: &PinBoard, pointer: Pos2, on_screen: impl Fn(&MapPin) -> Option<Pos2>) -> Option<&MapPin>
{
    return board.pins().iter().rev().find(|pin| {
        return on_screen(pin)
            .is_some_and(|place| return head_of(place).distance(pointer) <= PIN_HEAD + PIN_REACH);
    });
}

/// The pins beside the map; clicking one goes to it.
pub(super) fn pin_list(ui: &mut egui::Ui, board: &PinBoard) -> Option<MapAction>
{
    let mut action = None;
    if let Some(problem) = board.problem()
    {
        ui.colored_label(ui.visuals().warn_fg_color, format!("They cannot be read: {problem}")).explained(&hints::PINS_UNREAD);
    }
    else if board.pins().is_empty()
    {
        ui.add_space(theme::BODY_SIZE);
        ui.vertical_centered(|ui| {
            ui.label("You set no pin yet.").explained(&hints::NO_PIN);
            ui.label(theme::muted(ui, "Right-click the map to set one."));
        });
    }
    egui::ScrollArea::vertical().id_salt("map_pin_rows").auto_shrink([false, false]).min_scrolled_height(0.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for pin in board.pins()
        {
            if pin_row(ui, pin, board.selected == Some(pin.id)).clicked()
            {
                action = Some(MapAction::GoToPin(pin.id));
            }
        }
    });
    return action;
}

fn pin_row(ui: &mut egui::Ui, pin: &MapPin, is_selected: bool) -> egui::Response
{
    let name = if pin.name.trim().is_empty() { "Pin without a name" } else { pin.name.as_str() };
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_selected, name));
    let colors = colors(ui);
    if is_selected || response.hovered() || response.has_focus()
    {
        let fill = if is_selected { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(row, egui::CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let color = if pin.is_done { colors.faint } else { PIN_COLOR };
    Icon::Pin.paint(ui.painter(), pos2(row.left() + 18.0, row.center().y), 18.0, color);
    let ink = if pin.is_done { colors.muted } else { colors.text };
    let left = row.left() + 38.0;
    let line = shortened_line(ui, name, row.right() - left - 8.0, ink);
    let done = if pin.is_done { "Done" } else { "" };
    let now = [done, pin.note.as_str()].into_iter().filter(|words| return !words.is_empty()).collect::<Vec<&str>>().join("\n");
    said_beside(&response, None, hints::PIN_ROW.named(name).now(now));
    if pin.note.is_empty()
    {
        ui.painter().galley(pos2(left, row.center().y - line.size().y / 2.0), line, ink);
        return response;
    }
    ui.painter().galley(pos2(left, row.top() + 4.0), line, ink);
    let first = pin.note.lines().next().unwrap_or_default();
    let below = shortened_line(ui, first, row.right() - left - 8.0, colors.faint);
    ui.painter().galley(pos2(left, row.center().y + 1.0), below, colors.faint);
    return response;
}

/// `edition` keeps the text of one pin out of the undo of another.
pub(super) fn pin_card(ui: &egui::Ui, canvas: Rect, map: &ShownMap, pin: &MapPin, edition: u32) -> Option<MapAction>
{
    let mut action = None;
    let corner = pos2(canvas.right() - 2.0 * CARD_MARGIN - super::view_controls::PLATE_SIDE, canvas.top() + CARD_MARGIN);
    egui::Area::new(egui::Id::new(PIN_CARD)).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner).show(ui.ctx(), |ui| {
        floating_frame(ui).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            let mut changed = pin.clone();
            let [x, y] = pin.world;
            let below = match map.model.district_at(pin.world)
            {
                Some(area) => format!("{area}, {x:.0}, {y:.0}"),
                None => format!("{x:.0}, {y:.0}"),
            };
            let tile = |ui: &mut egui::Ui| {
                Icon::Pin.show(ui, 30.0, PIN_COLOR).explained(&hints::PIN_CARD);
            };
            if card_head(ui, tile, &hints::PIN_CARD, hints::PIN_PLACE.named(below))
            {
                action = Some(MapAction::Deselect);
            }
            ui.add_space(4.0);
            let name = egui::TextEdit::singleline(&mut changed.name)
                .id_salt(("map_pin_name", edition, pin.id))
                .desired_width(f32::INFINITY)
                .hint_text("Name");
            ui.add(name).explained(&hints::PIN_NAME);
            let note = egui::TextEdit::multiline(&mut changed.note)
                .id_salt(("map_pin_note", edition, pin.id))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("Note");
            ui.add(note).explained(&hints::PIN_NOTE);
            ui.horizontal(|ui| {
                switch_line(ui, &mut changed.is_done, "Done").explained(&hints::PIN_DONE);
                if labeled_button(ui, Icon::Route, "Start a route here", Weight::Plain).explained(&hints::ROUTE_HERE).clicked()
                {
                    action = Some(MapAction::PlanRoute(Some(pin.world)));
                }
                if icon_button(ui, Icon::Remove, &hints::REMOVE_PIN).clicked()
                {
                    action = Some(MapAction::RemovePin(pin.id));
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
/// What can be done with the marker under a right click.
pub(super) fn marker_menu(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, hiding: Option<Hiding>) -> Option<MapAction>
{
    let place = Place::of(map, marker);
    let keys: Vec<MarkerKey> = place.items.iter().map(|(_, item)| return MarkerKey::of(item)).collect();
    ui.label(theme::strong(ui, place.name(marker), theme::BODY_SIZE)).explained(hints::HIDING_MENU.named(place.name(marker)));
    let one = if place.is_shared() { format!("all {} here", keys.len()) } else { "it".to_string() };
    let choices = [
        (format!("Fade {one}"), Some(Hiding::Faded), &marker_card::FADED),
        (format!("Hide {one}"), Some(Hiding::Invisible), &marker_card::INVISIBLE),
        (format!("Show {one} again"), None, &marker_card::SHOWN),
    ];
    let mut action = None;
    for (text, chosen, hint) in choices
    {
        // The keys belong to the item whose card is open, which this one need not be.
        if chosen != hiding && ui.button(text.as_str()).explained(hint.named(text).keyed("")).clicked()
        {
            action = Some(MapAction::Hide(keys.clone(), chosen));
            ui.close_menu();
        }
    }
    return action;
}

pub(super) fn place_menu(ui: &mut egui::Ui, place: [f64; 2]) -> Option<MapAction>
{
    let mut action = None;
    let [x, y] = place;
    let choices = [
        (&hints::SET_PIN, MapAction::AddPin(place)),
        (&hints::ROUTE_HERE, MapAction::PlanRoute(Some(place))),
        (&hints::COPY_PLACE, MapAction::CopyText(format!("{x:.1}, {y:.1}"))),
    ];
    for (hint, chosen) in choices
    {
        if ui.button(hint.name).explained(hint).clicked()
        {
            action = Some(chosen);
            ui.close_menu();
        }
    }
    ui.allocate_space(vec2(120.0, 0.0));
    return action;
}
