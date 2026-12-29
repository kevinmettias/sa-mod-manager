//! What the user hid from the map: each item with the way it is hidden, and the
//! buttons that bring it back.

use eframe::egui::{self, CornerRadius, Rect, UiBuilder, pos2, vec2};
use super::MapAction;
use super::card_beside::said_beside;
use super::category_list::shortened_line;
use super::markers::look_of_marker;
use super::super::hint::Explained;
use super::super::hints::map_lists as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, icon_button, icon_toggle};
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::pins::Hiding;

const ROW_HEIGHT: f32 = 42.0;
const BADGE: f32 = 10.0;

/// The hidden items this map has, by their place in the model's list. Those of
/// another episode of the game are kept and not listed here.
pub(super) fn hidden_markers(panel: &MapPanelState, map: &ShownMap) -> Vec<(usize, Hiding)>
{
    let markers = map.model.markers.iter().enumerate();
    return markers.filter_map(|(index, marker)| return Some((index, panel.pins.hiding(marker)?))).collect();
}

pub(super) fn hidden_list(ui: &mut egui::Ui, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let hidden = hidden_markers(panel, map);
    if hidden.is_empty()
    {
        ui.add_space(theme::BODY_SIZE);
        ui.vertical_centered(|ui| {
            ui.label("Nothing is hidden.").explained(&hints::NOTHING_HIDDEN);
            ui.add(egui::Label::new(theme::muted(ui, "Hide an item on its card, with a right click on its marker, or with H while its card is open.")).wrap());
        });
        return None;
    }
    let mut action = None;
    let keys = || {
        let markers = hidden.iter().filter_map(|(index, _)| return map.model.markers.get(*index));
        return markers.map(MarkerKey::of).collect::<Vec<MarkerKey>>();
    };
    ui.horizontal(|ui| {
        let count = if hidden.len() == 1 { "1 item".to_string() } else { format!("{} items", hidden.len()) };
        ui.label(theme::muted(ui, count)).explained(&hints::HIDDEN_COUNT);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Show all").explained(&hints::SHOW_ALL_HIDDEN).clicked()
            {
                action = Some(MapAction::Hide(keys(), None));
            }
            for (hiding, hint) in [(Hiding::Invisible, &hints::ALL_INVISIBLE), (Hiding::Faded, &hints::ALL_FADED)]
            {
                let is_new = hidden.iter().any(|(_, how)| return *how != hiding);
                let refused = if is_new { "" } else { "All of them are drawn like this already." };
                if ui.add_enabled(is_new, egui::Button::new(hint.name).small()).explained(hint.refused(refused)).clicked()
                {
                    action = Some(MapAction::Hide(keys(), Some(hiding)));
                }
            }
        });
    });
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_hidden").auto_shrink([false, false]).min_scrolled_height(0.0);
    ui.spacing_mut().item_spacing.y = 1.0;
    let drawn = rows.show_rows(ui, ROW_HEIGHT, hidden.len(), |ui, rows| {
        for (index, hiding) in hidden.get(rows).unwrap_or_default()
        {
            if let Some(marker) = map.model.markers.get(*index)
            {
                action = hidden_row(ui, panel, map, (*index, marker), *hiding).or(action.take());
            }
        }
    });
    fade_ends(ui, &drawn);
    return action;
}

fn hidden_row(
    ui: &mut egui::Ui,
    panel: &MapPanelState,
    map: &ShownMap,
    (index, marker): (usize, &MapMarker),
    hiding: Hiding,
) -> Option<MapAction>
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    let is_selected = panel.selected.as_ref().is_some_and(|key| return key.is(marker));
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_selected, &marker.item_name);
    });
    let colors = colors(ui);
    if is_selected || ui.rect_contains_pointer(row) || response.has_focus()
    {
        let fill = if is_selected { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let badge = pos2(row.left() + 8.0 + BADGE, row.center().y);
    let mut faint = ui.painter().clone();
    faint.multiply_opacity(if hiding == Hiding::Faded { 0.55 } else { 0.25 });
    look_of_marker(map, marker).paint_marker(&faint, badge, BADGE, Standing::of(marker));

    let buttons = Rect::from_min_max(pos2(row.right() - 2.0 * ICON_BUTTON_SIDE - 4.0, row.top()), pos2(row.right() - 4.0, row.bottom()));
    let left = badge.x + BADGE + 10.0;
    let width = buttons.left() - left - 6.0;
    let name = shortened_line(ui, &marker.item_name, width, colors.text);
    ui.painter().galley(pos2(left, row.top() + 4.0), name, colors.text);
    let how = if hiding == Hiding::Faded { "Faded" } else { "Invisible" };
    let below = shortened_line(ui, &format!("{how} \u{b7} {}", map.category_name(&marker.category)), width, colors.faint);
    ui.painter().galley(pos2(left, row.center().y + 1.0), below, colors.faint);

    let mut action = None;
    ui.allocate_new_ui(UiBuilder::new().max_rect(buttons).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let is_invisible = hiding == Hiding::Invisible;
        let hint = if is_invisible { &hints::MAKE_FADED } else { &hints::MAKE_INVISIBLE };
        if icon_toggle(ui, Icon::EyeOff, hint, is_invisible).clicked()
        {
            let other = if is_invisible { Hiding::Faded } else { Hiding::Invisible };
            action = Some(MapAction::Hide(vec![MarkerKey::of(marker)], Some(other)));
        }
        if icon_button(ui, Icon::Eye, &hints::SHOW_AGAIN).clicked()
        {
            action = Some(MapAction::Hide(vec![MarkerKey::of(marker)], None));
        }
    });
    said_beside(&response, Some((map, marker, None)), hints::HIDDEN_ROW.named(&marker.item_name).now(how));
    if action.is_none() && response.clicked()
    {
        action = Some(MapAction::GoTo(index));
    }
    return action;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn nothing_is_hidden_until_the_user_hides_it()
    {
        assert!(hidden_markers(&MapPanelState::default(), &sample_map()).is_empty());
    }
}
