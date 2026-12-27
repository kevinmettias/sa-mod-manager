//! Game-folder files under mod areas that no enabled mod provides (MO2's overwrite).

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{fold_card, told};

pub(in crate::views) const OVERWRITE_PANEL_MAX_HEIGHT: f32 = 200.0;

pub(in crate::views) const OVERWRITE_VISIBLE_FILE_LIMIT: usize = 2000;

impl ManagerWindow
{

    /// MO2's "overwrite": game-folder files under mod areas that no enabled mod
    /// provides — installed by hand or left by a tool. Computed on the last
    /// content scan; the manager never touches these, so they persist across runs.
    pub(in crate::views) fn overwrite_panel(&mut self, ui: &mut egui::Ui)
    {
        let state = match (self.content.index.is_some(), self.overwrite_files.len())
        {
            (false, _) => "Not looked for yet".to_string(),
            (true, 0) => "None".to_string(),
            (true, 1) => "1 file that no enabled mod provides".to_string(),
            (true, count) => format!("{count} files that no enabled mod provides"),
        };
        fold_card(Icon::Folder, "Unmanaged files", &state).show(ui, |ui| self.unmanaged_files(ui));
    }

    fn unmanaged_files(&mut self, ui: &mut egui::Ui)
    {
        if self.content.index.is_none()
        {
            told(ui, "Files that were put into the folders of mods by hand or by a tool. Finding them reads the files of every enabled mod.");
            if labeled_button(ui, Icon::Search, "Look for them", Weight::Plain).clicked()
            {
                self.rescan_content();
            }
            return;
        }
        let categories = self.content_categories();
        let mut area_words: Vec<String> = categories.loader_folders().folder().map(str::to_string).into_iter().collect();
        for word in crate::declared_names::script_component_words()
        {
            if !area_words.contains(&word)
            {
                area_words.push(word);
            }
        }
        let areas = if area_words.is_empty()
        {
            "mod areas".to_string()
        }
        else
        {
            area_words
                .iter()
                .map(|word| return format!("{word}/"))
                .collect::<Vec<_>>()
                .join(" or ")
        };
        if self.overwrite_files.is_empty()
        {
            told(ui, &format!(
                "No unmanaged files under {areas}: everything there is provided by an \
                 enabled mod or belongs to a loader."
            ));
            return;
        }
        told(ui, &format!(
            "Under {areas}, and provided by no enabled mod of this profile. They were put there by hand \
             or left by a tool, and the manager does not touch them."
        ));
        egui::ScrollArea::vertical()
            .id_salt("overwrite_files")
            .auto_shrink([false, true])
            .max_height(OVERWRITE_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for file in self
                    .overwrite_files
                    .iter()
                    .take(OVERWRITE_VISIBLE_FILE_LIMIT)
                {
                    ui.monospace(file);
                }
                let hidden = self.overwrite_files.len().saturating_sub(OVERWRITE_VISIBLE_FILE_LIMIT);
                if hidden > 0
                {
                    ui.weak(format!("{hidden} more not shown"));
                }
            });
    }
}
