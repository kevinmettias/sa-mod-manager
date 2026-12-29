//! The Bytes page before a file is open: the ones that were open before, the saves and programs of the game, and a
//! search for the file that has something in it.

use eframe::egui;
use std::path::PathBuf;
use super::super::super::window::ManagerWindow;
use super::super::hint::{Explained, Hint};
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_columns::{PageColumn, columns_from};
use super::super::page_parts::{ListLine, list_lines, titled_card, told};
use super::super::save_picker::saves_to_open_lines;
use super::Wish;
use crate::game_launch::game_program_names;
use crate::theme::colors;
use crate::workspace::byte_files::recent_files;

/// A line with the name of a file and its folder needs no more.
const LEAST_COLUMN: f32 = 420.0;
/// Of more saves the newest are offered. The others are found with Open.
const MOST_SAVES: usize = 8;

impl ManagerWindow
{
    pub(super) fn bytes_start(&mut self, ui: &mut egui::Ui, wish: &mut Option<Wish>)
    {
        let recent = self.bytes.recent.get_or_insert_with(recent_files).clone();
        let mut saves = self.saves_to_open();
        saves.truncate(MOST_SAVES);
        let root = self.game_root();
        let programs: Vec<PathBuf> = game_program_names(&root).into_iter().map(|name| return root.join(name)).filter(|program| return program.is_file()).collect();
        let (left, right) = (std::cell::Cell::new(None), std::cell::Cell::new(None));
        columns_from(LEAST_COLUMN, ui, self, [
            PageColumn::new(1.0, |_, ui| {
                titled_card(ui, Icon::Bytes, &hints::OPEN_ONE, |ui| {
                    told(ui, "A save, a program, a mod's data: any file will do. Nothing is changed before you write it. You can drop one here, too");
                    if labeled_button(ui, Icon::Folder, "Open a file\u{2026}", Weight::Main).explained(hints::OPEN.named("Open a file\u{2026}")).clicked()
                    {
                        *wish = Some(Wish::Open);
                    }
                });
                left.set(file_card(ui, Icon::Reload, &hints::OPENED_BEFORE, &recent));
            }),
            PageColumn::new(1.0, |window, ui| {
                if !saves.is_empty()
                {
                    titled_card(ui, Icon::Saves, &hints::SAVES_OF_GAME, |ui| right.set(saves_to_open_lines(ui, &saves, None)));
                }
                if let Some(program) = file_card(ui, Icon::Play, &hints::PROGRAMS_OF_GAME, &programs)
                {
                    right.set(Some(program));
                }
                window.search_without_file(ui);
            }),
        ]);
        self.save_titles.read_wanted(ui.ctx(), &root);
        if let Some(path) = left.take().or(right.take())
        {
            self.bytes.wants_open = Some(path);
        }
    }
}

/// Files, one below the other, with the folder of each. Returns the one that was clicked.
fn file_card(ui: &mut egui::Ui, icon: Icon, title: &'static Hint, files: &[PathBuf]) -> Option<PathBuf>
{
    if files.is_empty()
    {
        return None;
    }
    let mut chosen = None;
    titled_card(ui, icon, title, |ui| {
        list_lines(ui, |ui| {
            for file in files
            {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                let folder = file.parent().map(|folder| return folder.display().to_string()).unwrap_or_default();
                let line = ListLine { icon: Icon::File, color: colors(ui).muted, title: &name, told: &folder, is_chosen: false }.show(ui, |_| {});
                let line = line.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if line.explained(hints::A_FILE_TO_OPEN.named(name.as_ref()).now(folder)).clicked()
                {
                    chosen = Some(file.clone());
                }
            }
        });
    });
    return chosen;
}
