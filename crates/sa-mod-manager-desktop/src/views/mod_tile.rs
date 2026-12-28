//! What a mod looks like in every list: its own picture or a tile with its
//! first letter, and lines of text that end where the room ends.

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect};
use std::sync::Arc;
use super::state_marks::category_color;
use crate::theme::{self, colors};

/// How many colours the tiles have.
const TILE_COLORS: usize = 12;

/// How large the letter of a tile and the rounding of its corners are at most,
/// for its side. Large tiles have those of the other parts of the page.
const LETTER_SHARE: f32 = 0.7;
const CORNER_SHARE: f32 = 0.25;

/// Draw the picture of a mod in `area`. `shown` is 1 for a mod that is on, and
/// less for one that is to step back.
pub(super) fn paint_mod_tile(ui: &egui::Ui, area: Rect, [id, title]: [&str; 2], picture: Option<egui::TextureId>, shown: f32)
{
    // cast: allow: a corner is at most as round as that of a control
    let corner = CornerRadius::same((area.width() * CORNER_SHARE).min(f32::from(theme::CONTROL_CORNER)) as u8);
    if let Some(picture) = picture
    {
        let image = egui::Image::new(egui::load::SizedTexture::new(picture, area.size())).corner_radius(corner);
        image.tint(Color32::WHITE.gamma_multiply(shown)).paint_at(ui, area);
        return;
    }
    let colors = colors(ui);
    // The same mod keeps its colour, wherever it stands.
    let sum = id.bytes().fold(0_usize, |sum, byte| return sum.wrapping_mul(31).wrapping_add(usize::from(byte)));
    let hue = category_color(sum % TILE_COLORS);
    let ink = if ui.visuals().dark_mode { theme::mixed(hue, Color32::WHITE, 0.2) } else { theme::mixed(hue, Color32::BLACK, 0.5) };
    ui.painter().rect_filled(area, corner, theme::mixed(colors.raised, hue, 0.24 * shown));
    let letter = title.chars().find(|sign| return sign.is_alphanumeric()).unwrap_or('?');
    let font = theme::strong_font(ui.style(), theme::TITLE_SIZE.min(area.height() * LETTER_SHARE));
    ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, letter.to_uppercase(), font, ink.gamma_multiply(shown));
}

/// One line of text that ends in an ellipsis where the room ends.
pub(super) fn cut(ui: &egui::Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley>
{
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    return ui.fonts(|fonts| return fonts.layout_job(job));
}
