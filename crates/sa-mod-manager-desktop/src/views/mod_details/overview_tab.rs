//! The Overview tab of the mod info window: thumbnail, title, author, summary and the name and description editor.

use eframe::egui;
use super::super::mod_tile::paint_mod_tile;
use super::super::page_parts::text_field;
use crate::theme;
use super::super::cards::fold;
use super::super::super::window::ManagerWindow;
use super::MOD_CONFIG_PANEL_HEIGHT;

/// Thumbnail size and panel-rows used by the mod-details window.
pub(in crate::views) const THUMBNAIL_WIDTH: f32 = 220.0;

pub(in crate::views) const THUMBNAIL_HEIGHT: f32 = 150.0;

pub(in crate::views) const MOD_CONFIG_ROWS: usize = 6;

pub(in crate::views) const HALF: f32 = 2.0;

/// The side of the tile of a mod without a picture.
const TILE_SIDE: f32 = 64.0;

impl ManagerWindow
{

    pub(in crate::views) fn mod_details_overview_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let display = self.mod_display(id);
        let texture = display
            .thumbnail_path
            .as_deref()
            .and_then(|path| self.thumbnails.get_or_load(ui.ctx(), path))
            .map(|texture| texture.id());
        ui.horizontal(|ui| {
            let size = if texture.is_some() { egui::vec2(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT) } else { egui::Vec2::splat(TILE_SIDE) };
            let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            paint_mod_tile(ui, place, [id, &display.title], texture, 1.0);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(theme::strong(ui, display.title.as_str(), theme::TITLE_SIZE)).wrap());
                let author = display.author.as_deref().map(|author| return format!("by {author}"));
                let version = display.version.as_deref().map(|version| return format!("version {version}"));
                let about: Vec<String> = [author, version].into_iter().flatten().collect();
                if !about.is_empty()
                {
                    ui.label(theme::muted(ui, about.join("  ·  ")));
                }
                if let Some(url) = display.page_url.as_deref()
                {
                    if ui.link("Open page").on_hover_text(url).clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(url.to_string()));
                    }
                }
                if let Some(summary) = display.summary.as_deref()
                {
                    ui.label(summary);
                }
            });
        });
        ui.horizontal(|ui| {
            if ui
                .button("Refresh metadata")
                .on_hover_text(
                    "Re-read the package/readme and, for a confirmed Nexus/GitHub source, \
                     fetch the hosted name, description and picture",
                )
                .clicked()
            {
                self.refresh_mod_metadata(ui.ctx(), id);
            }
            ui.weak(format!("source: {}", display.title_source));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(MOD_CONFIG_PANEL_HEIGHT / HALF)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(description) = display.description.as_deref()
                {
                    ui.label(egui::RichText::new(description));
                }
                else
                {
                    ui.weak(
                        "No description yet. Refresh metadata to read the package readme or \
                         fetched hosted page, or add one below.",
                    );
                }
            });
        ui.separator();
        let mut name = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.display_name.clone())
            .unwrap_or_default();
        let mut summary = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.summary.clone())
            .unwrap_or_default();
        let mut description = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.description.clone())
            .unwrap_or_default();
        let mut save = false;
        fold("Edit name and description").show(ui, |ui| {
            ui.label("Name");
            ui.add(text_field(&mut name).desired_width(f32::INFINITY));
            ui.label("Summary");
            ui.add(text_field(&mut summary).desired_width(f32::INFINITY));
            ui.label("Description");
            ui.add(
                egui::TextEdit::multiline(&mut description)
                    .desired_rows(MOD_CONFIG_ROWS)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Save").clicked()
            {
                save = true;
            }
            ui.weak("Empty fields fall back to the fetched/local metadata.");
        });
        if save
        {
            self.set_mod_presentation(id, name.clone(), summary.clone(), description.clone());
            if let Some(details) = self.mod_info.as_mut()
            {
                details.edits.display_name = name;
                details.edits.summary = summary;
                details.edits.description = description;
            }
        }
    }
}
