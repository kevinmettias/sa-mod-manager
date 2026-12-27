//! The path of something kept on the disk, that can be copied or opened.

use eframe::egui::{self, Align, Layout};
use std::path::{Path, PathBuf};
use super::icons::{Icon, icon_button};
use super::page_parts::{FACT_NAME, left_label};
use crate::theme;

/// The room of the words before a path.
const PATH_LABEL: f32 = 72.0;

/// A path that can be copied, or opened in the file browser.
pub(super) fn path_line(ui: &mut egui::Ui, name: &str, path: &Path)
{
    path_after(ui, name, PATH_LABEL, path);
}

/// A path among facts, with its name in their column.
pub(super) fn path_fact(ui: &mut egui::Ui, name: &str, path: &Path)
{
    path_after(ui, name, FACT_NAME, path);
}

fn path_after(ui: &mut egui::Ui, name: &str, name_width: f32, path: &Path)
{
    let path: PathBuf = path.components().collect();
    let text = path.display().to_string();
    ui.horizontal(|ui| {
        left_label(ui, name, name_width);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Folder, "Show it in its folder").clicked()
            {
                show_in_folder(&path);
            }
            if icon_button(ui, Icon::Copy, "Copy the path").clicked()
            {
                ui.ctx().copy_text(text.clone());
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&text).size(theme::SMALL_SIZE)).truncate()).on_hover_text(&text);
            });
        });
    });
}

pub(super) fn show_in_folder(path: &Path)
{
    let mut browser = std::process::Command::new("explorer");
    let started = if path.is_dir() { browser.arg(path).spawn() } else { browser.arg("/select,").arg(path).spawn() };
    if let Err(err) = started
    {
        crate::prelude::log_warn!("could not show {}: {err}", path.display());
    }
}
