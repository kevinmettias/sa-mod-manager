//! The Completion panel: per-category checklist counts, missing items, true
//! completion percentages and manual marks for items the save leaves unknown.

use eframe::egui;
use super::super::san_andreas_mod_ui::{SanAndreasModUi, ROW_HEIGHT};
use super::LAUNCH_ARGS_FIELD_WIDTH;

impl SanAndreasModUi
{
    pub(in crate::ui) fn completion_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Completion");
        ui.label("True checklist from the loaded package data, beside the game's own percentage.");
        let install_root = self.game_root();
        self.completion.ensure_default_loaded(&install_root);
        ui.horizontal(|ui| {
            ui.label("Save");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.completion.save_path)
                    .hint_text("save file path"),
            );
            if ui.button("Load progress").clicked()
            {
                let path = self.completion.save_path.clone();
                let install_root = self.game_root();
                self.completion.load(&path, &install_root);
            }
        });
        if let Some(error) = &self.completion.error
        {
            let color = egui::Color32::from_rgb(200, 64, 64);
            ui.colored_label(color, error);
        }
        if let Some(message) = self.completion.loaded_source()
        {
            ui.label(message);
        }
        let Some(report) = self.completion.report.clone() else
        {
            ui.label("Open a save file to evaluate its completion checklist.");
            return;
        };
        if let Some(package) = &report.package
        {
            ui.monospace(format!(
                "{} {} {}",
                package.id, package.version, package.content_identity
            ));
        }
        if let Some(game_percent) = &report.game_percent
        {
            ui.strong(format!("Game percentage: {game_percent}"));
        }
        ui.strong(format!(
            "True percentage: {:.2}% by item, {:.2}% by category",
            report.true_percent_by_item, report.true_percent_by_category
        ));
        let mut marks: Vec<(String, String, bool)> = Vec::new();
        for category in &report.categories
        {
            ui.separator();
            ui.strong(format!(
                "{} ({}) {}/{} {:.2}% — missing {}, unknown {}",
                category.name,
                category.id,
                category.done,
                category.total,
                category.percent,
                category.missing,
                category.unknown
            ));
            if !category.missing_items.is_empty()
            {
                ui.collapsing(
                    format!("Missing ({} item(s))", category.missing_items.len()),
                    |ui| {
                        for item in &category.missing_items
                        {
                            ui.monospace(format!("{} — {}", item.id, item.name));
                        }
                    },
                );
            }
            if !category.unknown_items.is_empty()
            {
                if let Some(reason) = &category.unknown_reason
                {
                    ui.label(format!("Unknown: {reason}"));
                    for item in &category.unknown_items
                    {
                        ui.monospace(format!("{} — {}", item.id, item.name));
                    }
                }
                else
                {
                    ui.label("Unknown (the save does not record these; manual marks are kept apart)");
                    for item in &category.unknown_items
                    {
                        ui.horizontal(|ui| {
                            ui.monospace(format!("{} — {}", item.id, item.name));
                            if ui.button("done").clicked()
                            {
                                marks.push((category.id.clone(), item.id.clone(), true));
                            }
                            if ui.button("missing").clicked()
                            {
                                marks.push((category.id.clone(), item.id.clone(), false));
                            }
                        });
                    }
                }
            }
        }
        for (category, item, done) in marks
        {
            self.completion.mark(&category, &item, done);
        }
    }
}
