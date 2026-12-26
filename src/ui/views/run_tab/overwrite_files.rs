//! Game-folder files under mod areas that no enabled mod provides (MO2's overwrite).

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;

pub(in crate::ui::views) const OVERWRITE_PANEL_MAX_HEIGHT: f32 = 200.0;

pub(in crate::ui::views) const OVERWRITE_VISIBLE_FILE_LIMIT: usize = 2000;

impl SanAndreasModUi
{

    /// MO2's "overwrite": game-folder files under mod areas that no enabled mod
    /// provides — installed by hand or left by a tool. Computed on the last
    /// content scan; the manager never touches these, so they persist across runs.
    pub(in crate::ui::views) fn overwrite_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Unmanaged Files (Overwrite)");
        if self.content.index.is_none()
        {
            ui.weak("Run Analyze content (left panel) to detect unmanaged files.");
            return;
        }
        let categories = self.content_categories();
        let mut area_words: Vec<String> = categories.loader_folders().folder().map(str::to_string).into_iter().collect();
        for word in crate::constants::script_component_words()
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
            ui.label(format!(
                "No unmanaged files under {areas} — everything there is provided by an \
                 enabled mod or is loader infrastructure."
            ));
            return;
        }
        ui.label(format!(
            "{} file(s) under {areas} that no enabled mod in this profile provides. \
             Installed manually or left by a tool — the manager does not touch them.",
            self.overwrite_files.len()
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
