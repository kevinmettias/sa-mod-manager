//! The Files of a mod: all of them, with a search over them.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Margin, Sense, pos2, vec2};
use super::super::super::window::ManagerWindow;
use super::super::cards::card_frame;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::told;
use super::super::paths::show_in_folder;
use super::super::search_field::search_field;
use super::SHEET_MARGIN;
use crate::theme::{self, colors};

const FILE_HEIGHT: f32 = 24.0;
const SEARCH_WIDTH: f32 = 260.0;

impl ManagerWindow
{
    pub(super) fn mod_details_files_tab(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = &mut self.mod_info else
        {
            return;
        };
        egui::Frame::new().inner_margin(Margin::same(SHEET_MARGIN as i8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let Some(root) = &details.source_root else
            {
                told(ui, "Its files are not in the library, so they cannot be listed.");
                return;
            };
            let mut is_folder_wanted = false;
            ui.horizontal(|ui| {
                search_field(ui, &mut details.file_search, SEARCH_WIDTH, ["Search files", "Part of a name or of a folder. Escape empties it"]);
                let needle = details.file_search.trim().to_lowercase();
                let fitting = files_with(&details.files, &needle).count();
                let count = if needle.is_empty() { counted(fitting) } else { format!("{fitting} of {}", counted(details.files.len())) };
                ui.label(theme::muted(ui, count));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    is_folder_wanted = labeled_button(ui, Icon::Folder, "Open the folder", Weight::Plain).clicked();
                });
            });
            if is_folder_wanted
            {
                show_in_folder(root);
            }
            let needle = details.file_search.trim().to_lowercase();
            let fitting: Vec<&String> = files_with(&details.files, &needle).collect();
            card_frame(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical().id_salt("mod_files").auto_shrink(false).show_rows(ui, FILE_HEIGHT, fitting.len(), |ui, range| {
                    for file in fitting.get(range).unwrap_or_default()
                    {
                        file_line(ui, file);
                    }
                });
            });
        });
    }
}

fn counted(files: usize) -> String
{
    return if files == 1 { "1 file".to_string() } else { format!("{files} files") };
}

/// `needle` is in small letters. An empty one fits every file.
fn files_with<'a>(files: &'a [String], needle: &'a str) -> impl Iterator<Item = &'a String>
{
    return files.iter().filter(move |file| return needle.is_empty() || file.to_lowercase().contains(needle));
}

/// The folder of a file is quieter than its name.
fn file_line(ui: &mut egui::Ui, file: &str)
{
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FILE_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, file));
    let colors = colors(ui);
    if response.hovered()
    {
        ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.hovered, 0.6));
    }
    let name_at = file.rfind('/').map_or(0, |slash| return slash.saturating_add(1));
    let (folder, name) = file.split_at(name_at);
    let mut words = egui::text::LayoutJob::default();
    let format = |color: Color32| return egui::TextFormat::simple(FontId::monospace(theme::SMALL_SIZE), color);
    words.append(folder, 0.0, format(colors.faint));
    words.append(name, 0.0, format(colors.text));
    words.wrap = egui::text::TextWrapping::truncate_at_width((area.width() - 16.0).max(0.0));
    let words = ui.fonts(|fonts| return fonts.layout_job(words));
    let at = pos2(area.left() + 8.0, area.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, colors.text);
    if response.on_hover_text(format!("{file}\nA click copies it")).clicked()
    {
        ui.ctx().copy_text(file.to_string());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_search_finds_folders_and_names_in_any_case()
    {
        let files = ["models/Car.dff", "models/car.txd", "readme.txt"].map(str::to_string);
        assert_eq!(files_with(&files, "car").count(), 2);
        assert_eq!(files_with(&files, "models/").count(), 2);
        assert_eq!(files_with(&files, "").count(), 3);
        assert_eq!(counted(1), "1 file");
    }
}
