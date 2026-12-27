//! Status tints, ModLoader/ASI badge colors and the mod color-label swatches.

use eframe::egui;

pub(super) const RUNNING_STATUS_RED: u8 = 120;

pub(super) const RUNNING_STATUS_GREEN: u8 = 190;

pub(super) const RUNNING_STATUS_BLUE: u8 = 120;

pub(super) const FOLDER_LOADER_BADGE_RED: u8 = 90;

pub(super) const FOLDER_LOADER_BADGE_GREEN: u8 = 150;

pub(super) const FOLDER_LOADER_BADGE_BLUE: u8 = 220;

pub(super) const PLUGIN_BADGE_RED: u8 = 220;

pub(super) const PLUGIN_BADGE_GREEN: u8 = 140;

pub(super) const PLUGIN_BADGE_BLUE: u8 = 60;

/// The preset color-label palette for mod annotations (name → swatch), mirroring
/// MO2's color labels. Names are what get persisted.
pub(super) const MOD_COLORS: [(&str, egui::Color32); 7] = [
    ("red", egui::Color32::from_rgb(210, 80, 80)),
    (
        "orange",
        egui::Color32::from_rgb(PLUGIN_BADGE_RED, PLUGIN_BADGE_GREEN, PLUGIN_BADGE_BLUE),
    ),
    ("yellow", egui::Color32::from_rgb(210, 190, 80)),
    (
        "green",
        egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        ),
    ),
    (
        "blue",
        egui::Color32::from_rgb(
            FOLDER_LOADER_BADGE_RED,
            FOLDER_LOADER_BADGE_GREEN,
            FOLDER_LOADER_BADGE_BLUE,
        ),
    ),
    ("purple", egui::Color32::from_rgb(170, 120, 210)),
    ("gray", egui::Color32::from_rgb(150, 150, 150)),
];

/// Resolve a stored color-label name to its swatch color.
pub(super) fn meta_color(name: &str) -> Option<egui::Color32>
{
    return MOD_COLORS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, color)| *color);
}
