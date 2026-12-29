//! The Files of a mod: by their folders, with a search over them and a choice of
//! their kind.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Margin, Sense, pos2, vec2};
use super::super::super::window::{FileChoice, ManagerWindow};
use super::file_kinds::{counted, kind_chips, kinds_of, measured};
use super::human_bytes;
use super::super::cards::card_frame;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::mod_tile::cut;
use super::super::page_parts::told;
use super::super::paths::show_in_folder;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::search_field::search_field;
use super::SHEET_MARGIN;
use crate::prelude::ModFile;
use crate::theme::{self, colors};

const FILE_HEIGHT: f32 = 24.0;

/// How far the names of files stand in from the name of their folder.
const FILE_INDENT: f32 = 26.0;
const SEARCH_WIDTH: f32 = 260.0;

/// The columns at the right of a file: what it is, and how large.
const KIND_WIDTH: f32 = 150.0;
const SIZE_WIDTH: f32 = 72.0;
const COLUMN_GAP: f32 = 12.0;

/// The room at the right that the bar of the list floats over.
const BAR_WIDTH: f32 = 12.0;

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
                search_field(ui, &mut details.file_search, SEARCH_WIDTH, &hints::mods::SEARCH_FILES);
                let needle = details.file_search.trim().to_lowercase();
                let listed = files_with(&details.files, &needle).filter(|file| return details.file_choice.takes(file));
                let count = listed.clone().count();
                let all = details.files.len();
                let measure = measured(listed);
                let measure = if count == all { measure } else { format!("{measure}  \u{b7}  of {}", counted(all)) };
                ui.label(theme::muted(ui, measure)).explained(&hints::mods::HOW_LARGE);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    is_folder_wanted = labeled_button(ui, Icon::Folder, "Open the folder", Weight::Plain).explained(&hints::mods::OPEN_FOLDER).clicked();
                });
            });
            if is_folder_wanted
            {
                show_in_folder(root);
            }
            let kinds = kinds_of(&details.files);
            if kinds.len() > 1 && let Some(clicked) = kind_chips(ui, &kinds, &details.file_choice)
            {
                // A second click on a kind lists all files again.
                details.file_choice = if clicked == details.file_choice { FileChoice::All } else { clicked };
            }
            let needle = details.file_search.trim().to_lowercase();
            let rows = by_folder(files_with(&details.files, &needle).filter(|file| return details.file_choice.takes(file)));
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
                            FileRow::Folder { name, files, bytes } => folder_line(ui, name, [&files.to_string(), &human_bytes(*bytes)]),
                            FileRow::File(file) => file_line(ui, file),
                        }
                    }
                });
                fade_ends(ui, &list);
            });
        });
    }
}

/// `needle` is in small letters. An empty one fits every file.
fn files_with<'a>(files: &'a [ModFile], needle: &'a str) -> impl Iterator<Item = &'a ModFile> + Clone
{
    return files.iter().filter(move |file| return needle.is_empty() || file.path.to_lowercase().contains(needle));
}

/// A line of the list.
enum FileRow<'a>
{
    /// A folder, with how many of the listed files are right in it and how large they are.
    Folder { name: &'a str, files: usize, bytes: u64 },
    /// A file, which stands below its folder.
    File(&'a ModFile),
}

/// A path as its folder and its name. The folder of the mod itself has no name.
fn folder_and_name(file: &str) -> (&str, &str)
{
    return file.rsplit_once('/').unwrap_or(("", file));
}

/// The files below the folders they are in. Those of the mod's own folder come first.
fn by_folder<'a>(files: impl Iterator<Item = &'a ModFile>) -> Vec<FileRow<'a>>
{
    let mut folders: std::collections::BTreeMap<&str, Vec<&ModFile>> = std::collections::BTreeMap::new();
    for file in files
    {
        folders.entry(folder_and_name(&file.path).0).or_default().push(file);
    }
    let mut rows = Vec::new();
    for (name, files) in folders
    {
        let bytes = files.iter().fold(0_u64, |bytes, file| return bytes.saturating_add(file.bytes));
        rows.push(FileRow::Folder { name, files: files.len(), bytes });
        rows.extend(files.into_iter().map(FileRow::File));
    }
    return rows;
}

fn folder_line(ui: &mut egui::Ui, folder: &str, [files, size]: [&str; 2])
{
    let words = if folder.is_empty() { "The mod's own folder" } else { folder };
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FILE_HEIGHT), Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
    let colors = colors(ui);
    let middle = area.center().y;
    Icon::Folder.paint(ui.painter(), pos2(area.left() + 15.0, middle), 14.0, colors.muted);
    let mut line = egui::text::LayoutJob::default();
    line.append(words, 0.0, egui::TextFormat::simple(theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.text));
    line.append(files, 8.0, egui::TextFormat::simple(FontId::proportional(theme::SMALL_SIZE), colors.faint));
    line.wrap = egui::text::TextWrapping::truncate_at_width((area.width() - FILE_INDENT - SIZE_WIDTH - BAR_WIDTH).max(0.0));
    let line = ui.fonts(|fonts| return fonts.layout_job(line));
    ui.painter().galley(pos2(area.left() + FILE_INDENT, middle - line.size().y / 2.0), line, colors.text);
    size_at_the_end(ui, area, size, colors.muted);
    response.explained(hints::mods::FOLDER_OF_FILES.named(words));
}

fn size_at_the_end(ui: &egui::Ui, area: egui::Rect, size: &str, color: egui::Color32)
{
    let end = pos2(area.right() - BAR_WIDTH, area.center().y);
    ui.painter().text(end, egui::Align2::RIGHT_CENTER, size, FontId::proportional(theme::SMALL_SIZE), color);
}

fn file_line(ui: &mut egui::Ui, file: &ModFile)
{
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FILE_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &file.path));
    let colors = colors(ui);
    if response.hovered()
    {
        ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.hovered, 0.6));
    }
    let kind = file.kind.as_ref().map_or_else(|| return "Not copied".to_string(), |kind| return kind.label());
    let kind_from = area.right() - BAR_WIDTH - SIZE_WIDTH - KIND_WIDTH;
    let name_from = area.left() + FILE_INDENT;
    let name = folder_and_name(&file.path).1;
    let columns = [
        (name_from, kind_from - COLUMN_GAP - name_from, name, FontId::monospace(theme::SMALL_SIZE), if file.kind.is_some() { colors.text } else { colors.muted }),
        (kind_from, KIND_WIDTH, &kind, FontId::proportional(theme::SMALL_SIZE), colors.muted),
    ];
    for (left, room, words, font, color) in columns
    {
        let words = cut(ui, words, font, color, room.max(0.0));
        ui.painter().galley(pos2(left, area.center().y - words.size().y / 2.0), words, color);
    }
    size_at_the_end(ui, area, &human_bytes(file.bytes), colors.muted);
    let now = file.target.as_ref().map_or_else(|| return "It stays out of the game".to_string(), |target| return format!("In the game: {target}"));
    if response.explained(hints::mods::FILE_OF_MOD.named(&file.path).now(now)).clicked()
    {
        ui.ctx().copy_text(file.path.clone());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn file(path: &str) -> ModFile
    {
        return ModFile { path: path.to_string(), bytes: 4, kind: None, target: None };
    }

    #[test]
    fn files_stand_below_their_folders()
    {
        let files = ["models/Car.dff", "models/cars/a.txd", "models/car.txd", "readme.txt"].map(file);
        let told: Vec<String> = by_folder(files.iter())
            .iter()
            .map(|row| {
                return match row
                {
                    FileRow::Folder { name, files, bytes } => format!("{name}/ {files} {bytes}"),
                    FileRow::File(file) => file.path.clone(),
                };
            })
            .collect();
        let expected = ["/ 1 4", "readme.txt", "models/ 2 8", "models/Car.dff", "models/car.txd", "models/cars/ 1 4", "models/cars/a.txd"];
        assert_eq!(told, expected);
    }

    #[test]
    fn a_search_finds_folders_and_names_in_any_case()
    {
        let files = ["models/Car.dff", "models/car.txd", "readme.txt"].map(file);
        assert_eq!(files_with(&files, "car").count(), 2);
        assert_eq!(files_with(&files, "models/").count(), 2);
        assert_eq!(files_with(&files, "").count(), 3);
    }
}
