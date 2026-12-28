//! The search over a list: a field with a glass before the words, and a cross
//! behind them once there are some. Escape empties it.

use eframe::egui::{self, Key, Margin, Rect, Vec2, pos2};
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{ICON_BUTTON_SIDE, Icon, icon_button};
use crate::theme::colors;

/// The name of the hint stands in the field while it is empty.
pub(super) fn search_field<'a>(ui: &mut egui::Ui, search: &mut String, width: f32, said: impl Into<Said<'a>>) -> egui::Response
{
    let said = said.into();
    let field = egui::TextEdit::singleline(search)
        .desired_width(width)
        .margin(Margin { left: 30, right: 28, top: 5, bottom: 5 })
        .hint_text(said.name().to_string());
    let field = ui.add(field).explained(said);
    let ink = colors(ui).muted;
    // The field's own rectangle is that of its text, inside the margin.
    Icon::Search.paint(ui.painter(), pos2(field.rect.left() - 14.0, field.rect.center().y), 14.0, ink);
    // The field gives the keyboard back on Escape in the same frame.
    let is_escaped = ui.input(|input| return input.key_pressed(Key::Escape));
    if is_escaped && (field.has_focus() || field.lost_focus())
    {
        search.clear();
    }
    if !search.is_empty()
    {
        let close = Rect::from_center_size(pos2(field.rect.right() + 13.0, field.rect.center().y), Vec2::splat(ICON_BUTTON_SIDE));
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(close));
        if icon_button(&mut corner, Icon::Close, &hints::window::EMPTY_SEARCH).clicked()
        {
            search.clear();
        }
    }
    return field;
}
