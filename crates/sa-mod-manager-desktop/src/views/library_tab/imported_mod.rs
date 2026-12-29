//! One imported mod: a line with its picture and its name, and below it, once
//! it is opened, where its files go and where they are kept.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Margin, Rect, Sense, Stroke, Vec2, collapsing_header::CollapsingState, pos2, vec2};
use super::super::super::state::ModConfigItem;
use super::super::super::window::{LibraryEntry, ManagerWindow};
use super::super::cards::overline;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::mod_words::{about_mod, places_in_words};
use super::super::paths::path_line;
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 58.0;
const PICTURE_SIDE: f32 = 40.0;
const PICTURE_AT: f32 = 12.0;
const NAME_AT: f32 = 64.0;

/// The room at the right end for the button that adds the mod, or for the words
/// that the profile has it.
const ADD_ROOM: f32 = 122.0;
const ADDED_ROOM: f32 = 156.0;

/// A line narrower than this has a sign alone there, so that the name of the mod
/// is read whole.
const WITH_WORDS: f32 = 460.0;
const SIGN_ROOM: f32 = 80.0;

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
        let has_words = area.width() >= WITH_WORDS;
        let room = match (has_words, item.in_selected_profile)
        {
            (false, _) => SIGN_ROOM,
            (true, true) => ADDED_ROOM,
            (true, false) => ADD_ROOM,
        };
        let width = area.right() - room - left;
        let name = cut(ui, title, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, width);
        let about = about(entry, item).map(|text| return cut(ui, &text, FontId::proportional(theme::SMALL_SIZE), colors.muted, width));
        let below = name.size().y + 1.0;
        // A name with nothing under it stands in the middle.
        let height = about.as_ref().map_or(name.size().y, |about| return below + about.size().y);
        let top = middle - height / 2.0;
        ui.painter().galley(pos2(left, top), name, colors.text);
        if let Some(about) = about
        {
            ui.painter().galley(pos2(left, top + below), about, colors.muted);
        }

        let place = Rect::from_min_max(pos2(area.right() - room, area.top()), pos2(area.right() - 12.0, area.bottom()));
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
        let (mark, _) = side.allocate_exact_size(eframe::egui::Vec2::splat(ICON_SIDE), eframe::egui::Sense::hover());
        let openness = side.ctx().animate_bool(side.id().with("open"), !is_folded);
        super::super::cards::paint_fold_mark(side.painter(), mark.center(), openness, colors.faint);
        side.add_space(2.0);
        if item.in_selected_profile
        {
            let words = has_words.then(|| return side.label(theme::muted(&side, "In the profile")));
            let check = Icon::Check.show(&mut side, ICON_SIDE, colors.done);
            let sign = match words
            {
                Some(words) => words | check,
                None => check,
            };
            // The sign speaks for itself, and two hints at once would hide each other.
            if sign.explained(&hints::mods::IN_PROFILE_SIGN).contains_pointer()
            {
                return line.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
        else
        {
            let add = match has_words
            {
                true => labeled_button(&mut side, Icon::Plus, "Add", Weight::Plain).explained(&hints::mods::ADD_TO_PROFILE),
                false => icon_button(&mut side, Icon::Plus, &hints::mods::ADD_TO_PROFILE),
            };
            if add.clicked()
            {
                self.add_mod_to_profile(&entry.id);
            }
        }
        let now = if item.in_selected_profile { "It is in the open profile" } else { "It is not in the open profile" };
        return line.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::mods::IMPORTED_MOD.named(title).now(now));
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
        overline(ui, hints::mods::INTO_THE_GAME.named("Where its files go"));
        self.install_locations(ui, item);
        ui.add_space(4.0);
        overline(ui, hints::mods::WHERE_KEPT.named("Where they are kept"));
        path_line(ui, &hints::mods::KEPT_PACKAGE, &item.config.package);
        if let Some(files) = &item.config.source_root
        {
            path_line(ui, &hints::mods::KEPT_FILES, files);
        }
        path_line(ui, &hints::mods::KEPT_SETTINGS, &item.path);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if labeled_button(ui, Icon::Text, "Details", Weight::Plain).explained(hints::mods::DETAILS.named("Details")).clicked()
            {
                self.open_mod_details(&entry.id);
            }
            if labeled_button(ui, Icon::Export, "Export as .wrap", Weight::Plain).explained(&hints::mods::EXPORT_WRAP).clicked()
            {
                self.export_mod_wrap(&entry.id);
            }
            if labeled_button(ui, Icon::Remove, "Remove from the library", Weight::Plain).explained(&hints::mods::REMOVE_FROM_LIBRARY).clicked()
            {
                self.request_remove_library_mod(&entry.id);
            }
        });
    }
}

/// What the line says under the name: who made it, which version, and what it
/// is, or that nobody knows where its files go. That they go somewhere is so for
/// nearly every mod and tells none from another.
fn about(entry: &LibraryEntry, item: &ModConfigItem) -> Option<String>
{
    let places = item.config.install_roots.len();
    return about_mod(&entry.display, (places == 0).then(|| return places_in_words(places)));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::{EffectiveDisplay, ModConfigJson, ModInstallRootJson};
    use std::path::PathBuf;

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
        assert_eq!(about(&LibraryEntry::new("roads".to_string(), display), &item).as_deref(), Some("Mara  ·  v1.2  ·  Rain that stays."));
        let repeated = EffectiveDisplay { title: "Wet Roads".to_string(), summary: Some("Wet Roads.".to_string()), ..EffectiveDisplay::default() };
        assert_eq!(about(&LibraryEntry::new("roads".to_string(), repeated), &item).as_deref(), Some("It is not known where its files go"));
        let bare = LibraryEntry::new("roads".to_string(), EffectiveDisplay::default());
        assert_eq!(about(&bare, &item).as_deref(), Some("It is not known where its files go"));

        let [source, target, kind] = [".", ".", "game"].map(str::to_string);
        let root = ModInstallRootJson { source, target, kind, enabled: true, optional: false };
        let mut placed = item;
        placed.config.install_roots.push(root);
        assert_eq!(about(&bare, &placed), None, "that is so for nearly every mod");
    }
}
