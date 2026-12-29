//! The path of something kept on the disk, that can be copied or opened.

use eframe::egui::{self, Align, Layout};
use std::path::{Component, Path, PathBuf};
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{Icon, icon_button};
use super::mod_tile::cut;
use super::page_parts::{FACT_NAME, left_label};
use crate::theme;

/// The room of the words before a path.
const PATH_LABEL: f32 = 72.0;

/// A path that can be copied, or opened in the file browser.
pub(super) fn path_line<'a>(ui: &mut egui::Ui, name: impl Into<Said<'a>>, path: &Path)
{
    path_after(ui, name, PATH_LABEL, path);
}

/// A path among facts, with its name in their column.
pub(super) fn path_fact<'a>(ui: &mut egui::Ui, name: impl Into<Said<'a>>, path: &Path)
{
    path_after(ui, name, FACT_NAME, path);
}

fn path_after<'a>(ui: &mut egui::Ui, name: impl Into<Said<'a>>, name_width: f32, path: &Path)
{
    let path: PathBuf = path.components().collect();
    let text = path.display().to_string();
    ui.horizontal(|ui| {
        left_label(ui, name, name_width);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Folder, hints::window::SHOW_IN_FOLDER.now(&text)).clicked()
            {
                show_in_folder(&path);
            }
            if icon_button(ui, Icon::Copy, hints::window::COPY_PATH.now(&text)).clicked()
            {
                ui.ctx().copy_text(text.clone());
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let font = egui::FontId::proportional(theme::SMALL_SIZE);
                let (room, color) = (ui.available_width(), theme::colors(ui).text);
                let shown = shortened(&path, |text| return cut(ui, text, font.clone(), color, f32::INFINITY).size().x <= room);
                ui.add(egui::Label::new(egui::RichText::new(shown).size(theme::SMALL_SIZE)).truncate()).explained(&text);
            });
        });
    });
}

/// The path, without the folders behind its drive that do not fit: its end tells which
/// folder or file it is.
fn shortened(path: &Path, is_fitting: impl Fn(&str) -> bool) -> String
{
    let (folders, drive): (Vec<Component<'_>>, Vec<Component<'_>>) =
        path.components().partition(|part| return matches!(part, Component::Normal(_)));
    let without = |left_out: usize| {
        let start = drive.iter().copied().chain((left_out > 0).then_some(Component::Normal("\u{2026}".as_ref())));
        return start.chain(folders.iter().skip(left_out).copied()).collect::<PathBuf>().display().to_string();
    };
    let last = folders.len().saturating_sub(1);
    return (0..last).map(without).find(|shown| return is_fitting(shown)).unwrap_or_else(|| return without(last));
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_long_path_keeps_its_drive_and_its_end()
    {
        let path = Path::new("F:\\Games\\Some Game\\library\\a_mod\\source");
        let within = |letters: usize| return shortened(path, |text| return text.chars().count() <= letters);
        assert_eq!(within(60), "F:\\Games\\Some Game\\library\\a_mod\\source");
        assert_eq!(within(27), "F:\\\u{2026}\\library\\a_mod\\source");
        assert_eq!(within(17), "F:\\\u{2026}\\a_mod\\source");
        assert_eq!(within(3), "F:\\\u{2026}\\source", "the last name is always there");
        assert_eq!(shortened(Path::new("F:\\"), |_| return false), "F:\\");
    }
}
