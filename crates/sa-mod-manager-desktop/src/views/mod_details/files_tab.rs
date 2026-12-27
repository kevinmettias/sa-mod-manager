//! The Files of a mod: all of them by their folders, with a search over them.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Margin, Sense, pos2, vec2};
use super::super::super::window::ManagerWindow;
use super::super::cards::card_frame;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::told;
use super::super::paths::show_in_folder;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::search_field::search_field;
use super::SHEET_MARGIN;
use crate::theme::{self, colors};

const FILE_HEIGHT: f32 = 24.0;

/// How far the names of files stand in from the name of their folder.
const FILE_INDENT: f32 = 26.0;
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
            let rows = by_folder(files_with(&details.files, &needle));
            card_frame(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                end_exactly(ui);
                // The list fades into the card, not into the page.
                ui.visuals_mut().panel_fill = colors(ui).surface;
                let list = egui::ScrollArea::vertical().id_salt("mod_files").auto_shrink(false).show_rows(ui, FILE_HEIGHT, rows.len(), |ui, range| {
                    for row in rows.get(range).unwrap_or_default()
                    {
                        match row
                        {
                            FileRow::Folder(folder, files) => folder_line(ui, folder, *files),
                            FileRow::File(file) => file_line(ui, file),
                        }
                    }
                });
                fade_ends(ui, &list);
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

/// A line of the list.
#[derive(Debug, PartialEq)]
enum FileRow<'a>
{
    /// A folder, and how many of the listed files are right in it.
    Folder(&'a str, usize),
    /// The whole path of a file, which stands below its folder.
    File(&'a str),
}

/// A path as its folder and its name. The folder of the mod itself has no name.
fn folder_and_name(file: &str) -> (&str, &str)
{
    return file.rsplit_once('/').unwrap_or(("", file));
}

/// The files below the folders they are in. Those of the mod's own folder come first.
fn by_folder<'a>(files: impl Iterator<Item = &'a String>) -> Vec<FileRow<'a>>
{
    let mut folders: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for file in files
    {
        folders.entry(folder_and_name(file).0).or_default().push(file);
    }
    let mut rows = Vec::new();
    for (folder, files) in folders
    {
        rows.push(FileRow::Folder(folder, files.len()));
        rows.extend(files.into_iter().map(FileRow::File));
    }
    return rows;
}

fn folder_line(ui: &mut egui::Ui, folder: &str, files: usize)
{
    let words = if folder.is_empty() { "The mod's own folder" } else { folder };
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FILE_HEIGHT), Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
    let colors = colors(ui);
    let middle = area.center().y;
    Icon::Folder.paint(ui.painter(), pos2(area.left() + 15.0, middle), 14.0, colors.muted);
    let mut line = egui::text::LayoutJob::default();
    line.append(words, 0.0, egui::TextFormat::simple(theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.text));
    line.append(&files.to_string(), 8.0, egui::TextFormat::simple(FontId::proportional(theme::SMALL_SIZE), colors.faint));
    line.wrap = egui::text::TextWrapping::truncate_at_width((area.width() - FILE_INDENT - 8.0).max(0.0));
    let line = ui.fonts(|fonts| return fonts.layout_job(line));
    ui.painter().galley(pos2(area.left() + FILE_INDENT, middle - line.size().y / 2.0), line, colors.text);
}

fn file_line(ui: &mut egui::Ui, file: &str)
{
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FILE_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, file));
    let colors = colors(ui);
    if response.hovered()
    {
        ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.hovered, 0.6));
    }
    let mut words = egui::text::LayoutJob::simple_singleline(folder_and_name(file).1.to_string(), FontId::monospace(theme::SMALL_SIZE), colors.muted);
    words.wrap = egui::text::TextWrapping::truncate_at_width((area.width() - FILE_INDENT - 8.0).max(0.0));
    let words = ui.fonts(|fonts| return fonts.layout_job(words));
    let at = pos2(area.left() + FILE_INDENT, area.center().y - words.size().y / 2.0);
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
    fn files_stand_below_their_folders()
    {
        let files = ["models/Car.dff", "models/cars/a.txd", "models/car.txd", "readme.txt"].map(str::to_string);
        let expected = [
            FileRow::Folder("", 1), FileRow::File("readme.txt"),
            FileRow::Folder("models", 2), FileRow::File("models/Car.dff"), FileRow::File("models/car.txd"),
            FileRow::Folder("models/cars", 1), FileRow::File("models/cars/a.txd"),
        ];
        assert_eq!(by_folder(files.iter()), expected);
    }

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
