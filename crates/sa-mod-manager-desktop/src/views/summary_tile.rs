//! Boxed summary tiles for a panel's headline counts.

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use super::super::theme::{self, colors};

pub(super) const SUMMARY_TILE_MIN_WIDTH: f32 = 112.0;

pub(super) struct SummaryTile<'a>
{
    pub(super) label: &'a str,
    pub(super) value: &'a str,
}

pub(super) fn summary_tile(ui: &mut egui::Ui, tile: SummaryTile<'_>)
{
    let colors = colors(ui);
    let frame = egui::Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0_f32, colors.line))
        .corner_radius(CornerRadius::same(theme::CARD_CORNER))
        .inner_margin(Margin::symmetric(12, 9));
    frame.show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(SUMMARY_TILE_MIN_WIDTH);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(theme::muted(ui, tile.label));
            ui.label(theme::strong(ui, tile.value, theme::TITLE_SIZE));
        });
    });
}
