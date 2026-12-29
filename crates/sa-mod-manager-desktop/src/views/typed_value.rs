//! A value that is shown as it is and can be typed over.

use eframe::egui;
use super::hint::{Explained, Said};
use super::page_parts::text_field;
use crate::theme;

/// A field with a value that is there. Returns what was typed instead, once Enter is pressed.
pub(super) fn typed_over<'a>(ui: &mut egui::Ui, name: &str, at: u64, text: &str, said: impl Into<Said<'a>>) -> Option<String>
{
    let id = ui.id().with((name, at));
    let mut typed = ui.data(|data| return data.get_temp::<String>(id)).unwrap_or_else(|| return text.to_string());
    let field = ui.add(text_field(&mut typed).id(id.with("field")).font(egui::FontId::monospace(theme::SMALL_SIZE)).desired_width(f32::INFINITY)).explained(said);
    if field.has_focus()
    {
        ui.data_mut(|data| data.insert_temp(id, typed));
        return None;
    }
    if !field.lost_focus()
    {
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    let is_meant = ui.input(|input| return input.key_pressed(egui::Key::Enter));
    return Some(typed).filter(|typed| return is_meant && typed != text);
}
