//! Cards: the raised plates that hold one thing each, and their headings.

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use super::super::theme::{self, colors};
use super::icons::{ICON_SIDE, Icon};

/// The room between two cards.
pub(super) const CARD_GAP: f32 = 10.0;

/// One plate over the ground of the page, as wide as there is room.
pub(super) fn card<Drawn>(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> Drawn
{
    let shown = card_frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        return draw(ui);
    });
    return shown.inner;
}

pub(super) fn card_frame(ui: &egui::Ui) -> egui::Frame
{
    let colors = colors(ui);
    return egui::Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0_f32, colors.line))
        .corner_radius(CornerRadius::same(theme::CARD_CORNER))
        .inner_margin(Margin::same(14));
}

/// A plate that lies over the map, so what is under it is shaded.
pub(super) fn floating_frame(ui: &egui::Ui) -> egui::Frame
{
    return card_frame(ui).shadow(ui.visuals().popup_shadow);
}

/// The heading of a card or a list, with its icon.
pub(super) fn heading(ui: &mut egui::Ui, icon: Icon, text: &str)
{
    let color = colors(ui).accent;
    icon.show(ui, ICON_SIDE, color);
    ui.label(theme::strong(ui, text, theme::SUBTITLE_SIZE));
}

/// A small heading over a part of a panel.
pub(super) fn overline(ui: &mut egui::Ui, text: &str)
{
    let color = colors(ui).faint;
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    ui.label(egui::RichText::new(text.to_uppercase()).font(font).color(color).extra_letter_spacing(0.6));
}
