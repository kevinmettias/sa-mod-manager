//! The Notes tab of the mod info window: color label, categories, note and import analysis notes.

use crate::ui::actions::ModCategoryToggle;
use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ANALYSIS_NOTES_MAX_HEIGHT, MOD_COLORS};

pub(in crate::ui::views) const MOD_COLOR_SWATCH_WIDTH: f32 = 22.0;

pub(in crate::ui::views) const MOD_COLOR_SWATCH_HEIGHT: f32 = 18.0;

pub(in crate::ui::views) const CATEGORY_INPUT_WIDTH: f32 = 160.0;

pub(in crate::ui::views) const NOTE_EDITOR_ROWS: usize = 4;

/// Notes recorded at import: risks, context hints and readme insights.
pub(in crate::ui::views) fn mod_details_analysis_notes(ui: &mut egui::Ui, notes: &[String])
{
    if notes.is_empty()
    {
        return;
    }
    ui.separator();
    egui::CollapsingHeader::new(format!("Analysis notes ({})", notes.len()))
        .id_salt("mod_analysis_notes")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for note in notes
                    {
                        ui.monospace(note);
                    }
                });
        });
}

impl SanAndreasModUi
{

    /// Editor for a mod's user annotations: color label, categories, and note.
    /// All mutations are deferred until after the widgets render, so `self.mod_meta`
    /// / `self.mod_info` are never borrowed while a setter (which takes `&mut self`)
    /// runs.
    pub(in crate::ui::views) fn mod_details_notes_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let meta = self.mod_meta.get(id).cloned().unwrap_or_default();
        let mut set_color: Option<Option<String>> = None;
        let mut toggle_category: Option<String> = None;
        let mut add_category = false;
        let mut save_note = false;

        ui.horizontal(|ui| {
            ui.label("Color");
            let swatch_size = egui::vec2(MOD_COLOR_SWATCH_WIDTH, MOD_COLOR_SWATCH_HEIGHT);
            for (name, color) in MOD_COLORS
            {
                let selected = meta.color.as_deref() == Some(name);
                let label = if selected { "●" } else { "  " };
                if ui
                    .add(egui::Button::new(label).fill(color).min_size(swatch_size))
                    .on_hover_text(name)
                    .clicked()
                {
                    set_color = Some(Some(name.to_string()));
                }
            }
            if ui.button("none").clicked()
            {
                set_color = Some(None);
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Categories");
            for category in &meta.categories
            {
                if ui
                    .button(format!("{category} ✕"))
                    .on_hover_text("Remove this category")
                    .clicked()
                {
                    toggle_category = Some(category.clone());
                }
            }
            if meta.categories.is_empty()
            {
                ui.weak("none yet");
            }
        });
        ui.horizontal(|ui| {
            if let Some(info) = self.mod_info.as_mut()
            {
                ui.add(
                    egui::TextEdit::singleline(&mut info.new_category)
                        .hint_text("new category")
                        .desired_width(CATEGORY_INPUT_WIDTH),
                );
            }
            if ui.button("Add").clicked()
            {
                add_category = true;
            }
        });

        ui.separator();
        ui.label("Note");
        if let Some(info) = self.mod_info.as_mut()
        {
            ui.add(
                egui::TextEdit::multiline(&mut info.edits.note)
                    .desired_rows(NOTE_EDITOR_ROWS)
                    .desired_width(f32::INFINITY),
            );
        }
        if ui.button("Save note").clicked()
        {
            save_note = true;
        }
        let analysis_notes: Vec<String> = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.notes.clone())
            .unwrap_or_default();
        mod_details_analysis_notes(ui, &analysis_notes);

        if let Some(color) = set_color
        {
            self.set_mod_color(id, color);
        }
        if let Some(category) = toggle_category
        {
            self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
        }
        if add_category
        {
            let category = self
                .mod_info
                .as_ref()
                .map(|info| info.new_category.trim().to_string())
                .unwrap_or_default();
            if !category.is_empty()
            {
                self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
                if let Some(info) = self.mod_info.as_mut()
                {
                    info.new_category.clear();
                }
            }
        }
        if save_note
        {
            let note = self
                .mod_info
                .as_ref()
                .map(|info| info.edits.note.clone())
                .unwrap_or_default();
            self.set_mod_note(id, note);
        }
    }
}
