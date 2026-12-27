//! One imported mod: a line with its picture and its name, and below it, once
//! it is opened, where its files go and where they are kept.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Margin, Rect, Sense, Stroke, Vec2, collapsing_header::CollapsingState, pos2, vec2};
use std::path::{Path, PathBuf};
use super::super::super::state::ModConfigItem;
use super::super::super::window::{LibraryEntry, ManagerWindow};
use super::super::cards::overline;
use super::super::icons::{ICON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::page_parts::left_label;
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 58.0;
const PICTURE_SIDE: f32 = 40.0;
const PICTURE_AT: f32 = 12.0;
const NAME_AT: f32 = 64.0;

/// The room at the right end for the button that adds the mod, or for the words
/// that the profile has it.
const ADD_ROOM: f32 = 122.0;
const ADDED_ROOM: f32 = 156.0;

/// The room of the words before a path.
const PATH_LABEL: f32 = 72.0;

/// A summary longer than this is read in the details.
const LONGEST_TEXT: usize = 420;

impl ManagerWindow
{
    pub(super) fn imported_mod(&mut self, ui: &mut egui::Ui, entry: &LibraryEntry)
    {
        let id = ui.make_persistent_id(("library_mod", &entry.id));
        let mut fold = CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let line = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), LINE_HEIGHT));
        let is_closed = fold.openness(ui.ctx()) <= 0.0;
        if is_closed && !ui.is_rect_visible(line)
        {
            ui.allocate_space(line.size());
            return;
        }
        let Some(item) = self.state.mods.iter().find(|item| return item.config.id == entry.id).cloned() else
        {
            return;
        };
        let colors = colors(ui);
        // The plate is drawn under the line, when its height is known.
        let plate = ui.painter().add(egui::Shape::Noop);
        let shown = ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let line = self.mod_line(ui, entry, &item, !fold.is_open());
            if line.clicked()
            {
                fold.toggle(ui);
            }
            fold.show_body_unindented(ui, |ui| {
                let frame = egui::Frame::new().inner_margin(Margin { left: 14, right: 14, top: 2, bottom: 14 });
                frame.show(ui, |ui| self.opened_mod(ui, entry, &item));
            });
            return line.hovered() || line.has_focus();
        });
        let (fill, edge) = match (is_closed, shown.inner)
        {
            (true, true) => (colors.hovered, colors.faint),
            (false, true) => (colors.surface, colors.faint),
            (_, false) => (colors.surface, colors.line),
        };
        let corner = CornerRadius::same(theme::CARD_CORNER);
        let area = Rect::from_min_size(shown.response.rect.min, vec2(line.width(), shown.response.rect.height()));
        ui.painter().set(plate, egui::epaint::RectShape::new(area, corner, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside));
    }

    /// The line of a mod. A click on it opens or closes what is below.
    fn mod_line(&mut self, ui: &mut egui::Ui, entry: &LibraryEntry, item: &ModConfigItem, is_folded: bool) -> egui::Response
    {
        let (area, line) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
        let title = entry.display.title.as_str();
        line.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !is_folded, title));
        let middle = area.center().y;
        let picture = entry.display.thumbnail_path.as_deref().and_then(|path| return self.thumbnails.get_or_load(ui.ctx(), path));
        let picture = picture.map(|texture| return texture.id());
        let tile = Rect::from_center_size(pos2(area.left() + PICTURE_AT + PICTURE_SIDE / 2.0, middle), Vec2::splat(PICTURE_SIDE));
        paint_mod_tile(ui, tile, [entry.id.as_str(), title], picture, 1.0);

        let colors = colors(ui);
        let left = area.left() + NAME_AT;
        let room = if item.in_selected_profile { ADDED_ROOM } else { ADD_ROOM };
        let width = area.right() - room - left;
        let name = cut(ui, title, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, width);
        let about = cut(ui, &about(entry, item), FontId::proportional(theme::SMALL_SIZE), colors.muted, width);
        let top = middle - (name.size().y + about.size().y + 1.0) / 2.0;
        let below = top + name.size().y + 1.0;
        ui.painter().galley(pos2(left, top), name, colors.text);
        ui.painter().galley(pos2(left, below), about, colors.muted);

        let place = Rect::from_min_max(pos2(area.right() - room, area.top()), pos2(area.right() - 12.0, area.bottom()));
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
        let chevron = if is_folded { Icon::ChevronRight } else { Icon::ChevronDown };
        chevron.show(&mut side, ICON_SIDE, colors.faint);
        side.add_space(2.0);
        if item.in_selected_profile
        {
            side.label(theme::muted(&side, "In the profile"));
            Icon::Check.show(&mut side, ICON_SIDE, colors.done);
        }
        else if labeled_button(&mut side, Icon::Plus, "Add", Weight::Plain).on_hover_text("Put it at the end of the profile's order").clicked()
        {
            self.add_mod_to_profile(&entry.id);
        }
        return line.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    fn opened_mod(&mut self, ui: &mut egui::Ui, entry: &LibraryEntry, item: &ModConfigItem)
    {
        ui.spacing_mut().item_spacing.y = 6.0;
        let text = entry.display.description.as_ref().filter(|text| return text.len() <= LONGEST_TEXT).or(entry.display.summary.as_ref());
        if let Some(text) = text
        {
            ui.add(egui::Label::new(theme::muted(ui, text.trim())).wrap());
        }
        ui.add_space(4.0);
        overline(ui, "Where its files go");
        self.install_locations(ui, item);
        ui.add_space(4.0);
        overline(ui, "Where they are kept");
        path_line(ui, "Package", &item.config.package);
        if let Some(files) = &item.config.source_root
        {
            path_line(ui, "Files", files);
        }
        path_line(ui, "Settings", &item.path);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if labeled_button(ui, Icon::Edit, "Details", Weight::Plain).on_hover_text("Its files, texts, conflicts and notes").clicked()
            {
                self.open_mod_details(&entry.id);
            }
            let hint = "Write its files and where they go into one package that can be imported again as it is";
            if labeled_button(ui, Icon::Export, "Export as .wrap", Weight::Plain).on_hover_text(hint).clicked()
            {
                self.export_mod_wrap(&entry.id);
            }
            let hint = "Take it out of the library. Its folders go to the trash";
            if labeled_button(ui, Icon::Remove, "Remove from the library", Weight::Plain).on_hover_text(hint).clicked()
            {
                self.request_remove_library_mod(&entry.id);
            }
        });
    }
}

/// What the line says under the name: who made it, which version, and what it
/// is or how many places its files go to.
fn about(entry: &LibraryEntry, item: &ModConfigItem) -> String
{
    let places = match item.config.install_roots.len()
    {
        0 => "It is not known where its files go".to_string(),
        1 => "Its files go to one place".to_string(),
        count => format!("Its files go to {count} places"),
    };
    let version = entry.display.version.as_ref().map(|version| {
        return if version.starts_with(|sign: char| return sign.is_ascii_digit()) { format!("v{version}") } else { version.clone() };
    });
    // A summary that starts as the name does says nothing new.
    let title = entry.display.title.trim_end_matches(['.', '…']);
    let summary = entry.display.summary.clone().filter(|summary| return title.is_empty() || !summary.starts_with(title));
    let told = [entry.display.author.clone(), version, Some(summary.unwrap_or(places))];
    return told.into_iter().flatten().filter(|text| return !text.trim().is_empty()).collect::<Vec<_>>().join("  ·  ");
}

/// A path that can be copied, or opened in the file browser.
fn path_line(ui: &mut egui::Ui, name: &str, path: &Path)
{
    let path: PathBuf = path.components().collect();
    let text = path.display().to_string();
    ui.horizontal(|ui| {
        left_label(ui, name, PATH_LABEL);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Folder, "Show it in its folder").clicked()
            {
                show_in_folder(&path);
            }
            if icon_button(ui, Icon::Copy, "Copy the path").clicked()
            {
                ui.ctx().copy_text(text.clone());
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&text).size(theme::SMALL_SIZE)).truncate()).on_hover_text(&text);
            });
        });
    });
}

fn show_in_folder(path: &Path)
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
    use crate::prelude::{EffectiveDisplay, ModConfigJson};

    #[test]
    fn a_line_tells_who_made_the_mod_and_what_it_is()
    {
        let item = ModConfigItem { path: PathBuf::new(), config: ModConfigJson::default(), in_selected_profile: false };
        let display = EffectiveDisplay {
            title: "Wet Roads".to_string(),
            author: Some("Mara".to_string()),
            version: Some("1.2".to_string()),
            summary: Some("Rain that stays.".to_string()),
            ..EffectiveDisplay::default()
        };
        assert_eq!(about(&LibraryEntry::new("roads".to_string(), display), &item), "Mara  ·  v1.2  ·  Rain that stays.");
        let repeated = EffectiveDisplay { title: "Wet Roads".to_string(), summary: Some("Wet Roads.".to_string()), ..EffectiveDisplay::default() };
        assert_eq!(about(&LibraryEntry::new("roads".to_string(), repeated), &item), "It is not known where its files go");
        let bare = LibraryEntry::new("roads".to_string(), EffectiveDisplay::default());
        assert_eq!(about(&bare, &item), "It is not known where its files go");
    }
}
