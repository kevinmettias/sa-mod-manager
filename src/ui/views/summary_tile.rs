//! Boxed summary tiles for a panel's headline counts.

use eframe::egui;

pub(super) const SUMMARY_TILE_MIN_WIDTH: f32 = 136.0;

pub(super) struct SummaryTile<'a>
{
    pub(super) label: &'a str,
    pub(super) value: &'a str,
}

pub(super) fn summary_tile(ui: &mut egui::Ui, tile: SummaryTile<'_>)
{
    let label = tile.label;
    let value = tile.value;
    ui.group(|ui| {
        ui.set_min_width(SUMMARY_TILE_MIN_WIDTH);
        ui.label(label);
        ui.strong(value);
    });
}
