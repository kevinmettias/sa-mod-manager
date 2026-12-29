//! What the user keeps about a mod: a colour, categories and a note. Below it is
//! what the import wrote down.

use eframe::egui::{self, Color32, Margin, Sense, Stroke, Vec2};
use std::collections::BTreeSet;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::chips::Chip;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{fold_card, text_field, titled_card, told};
use super::MOD_COLORS;
use crate::actions::ModCategoryToggle;
use crate::theme::{self, colors};

const MARK_SIDE: f32 = 28.0;
const CATEGORY_WIDTH: f32 = 180.0;
const NOTE_ROWS: usize = 5;

impl ManagerWindow
{
    pub(super) fn mod_details_notes_tab(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let id = item.config.id.as_str();
        self.color_card(ui, id);
        self.categories_card(ui, id);
        self.note_card(ui, id);
        let notes = &item.config.notes;
        if !notes.is_empty()
        {
            let count = if notes.len() == 1 { "1 line".to_string() } else { format!("{} lines", notes.len()) };
            fold_card(Icon::Clock, &hints::mods::IMPORT_NOTES, &count).keyed("import_notes").show(ui, |ui| {
                for note in notes
                {
                    ui.add(egui::Label::new(egui::RichText::new(note).size(theme::SMALL_SIZE)).wrap());
                }
            });
        }
    }

    fn color_card(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let chosen = self.mod_meta.get(id).and_then(|meta| return meta.color.clone());
        let mut asked: Option<Option<String>> = None;
        titled_card(ui, Icon::Flag, &hints::mods::COLOUR, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (name, color) in MOD_COLORS
                {
                    let is_chosen = chosen.as_deref() == Some(name);
                    if color_mark(ui, name, color, is_chosen).clicked()
                    {
                        // A second click takes it away again.
                        asked = Some((!is_chosen).then(|| return name.to_string()));
                    }
                }
            });
        });
        if let Some(color) = asked
        {
            self.set_mod_color(id, color);
        }
    }

    /// Every category in use is offered: one is chosen more often than made.
    fn categories_card(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let own: BTreeSet<String> = self.mod_meta.get(id).map(|meta| return meta.categories.iter().cloned().collect()).unwrap_or_default();
        let known: BTreeSet<String> = self.mod_meta.values().flat_map(|meta| return meta.categories.iter().cloned()).collect();
        let Some(details) = self.mod_info.as_mut() else
        {
            return;
        };
        let mut asked = None;
        titled_card(ui, Icon::Library, &hints::mods::CATEGORIES, |ui| {
            if known.is_empty()
            {
                told(ui, "None yet. A category you make here can be given to other mods too.");
            }
            else
            {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for category in &known
                    {
                        let chip = Chip::new(category, own.contains(category)).show(ui);
                        if chip.explained(hints::mods::HAS_CATEGORY.named(category)).clicked()
                        {
                            asked = Some(category.clone());
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                let field = text_field(&mut details.new_category).hint_text("A new category").desired_width(CATEGORY_WIDTH);
                let field = ui.add(field).explained(&hints::mods::NEW_CATEGORY);
                let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
                let name = details.new_category.trim();
                let why_not = if name.is_empty() { "No word is typed yet" } else { "" };
                let add = ui.add_enabled_ui(!name.is_empty(), |ui| {
                    return labeled_button(ui, Icon::Plus, "Add", Weight::Plain).explained(hints::mods::ADD_CATEGORY.refused(why_not)).clicked();
                });
                if (is_entered || add.inner) && !name.is_empty()
                {
                    // One it has already would be taken away by adding it.
                    asked = (!own.contains(name)).then(|| return name.to_string());
                    details.new_category.clear();
                }
            });
        });
        if let Some(category) = asked
        {
            self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
        }
    }

    fn note_card(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let is_changed = self.is_note_changed(id);
        let Some(details) = self.mod_info.as_mut() else
        {
            return;
        };
        let mut is_saved = false;
        titled_card(ui, Icon::Edit, &hints::mods::NOTE, |ui| {
            let field = egui::TextEdit::multiline(&mut details.edits.note).margin(Margin::symmetric(9, 7));
            let field = field.hint_text("What you want to remember about it").desired_rows(NOTE_ROWS).desired_width(f32::INFINITY);
            ui.add(field).explained(&hints::mods::NOTE);
            ui.horizontal(|ui| {
                let why_not = if is_changed { "" } else { "The note is saved as it is" };
                let save = ui.add_enabled_ui(is_changed, |ui| {
                    return labeled_button(ui, Icon::Check, "Save", Weight::Plain).explained(hints::mods::SAVE_NOTE.refused(why_not)).clicked();
                });
                is_saved = save.inner;
                ui.label(theme::muted(ui, "It is also saved when you close this window"));
            });
        });
        if is_saved
        {
            self.keep_typed_note(id);
        }
    }

    fn is_note_changed(&self, id: &str) -> bool
    {
        let kept = self.mod_meta.get(id).map_or("", |meta| return meta.note.as_str());
        return self.mod_info.as_ref().is_some_and(|details| return details.id == id && details.edits.note.trim() != kept.trim());
    }

    /// Save the note as it is typed, when it says something new.
    pub(super) fn keep_typed_note(&mut self, id: &str)
    {
        if self.is_note_changed(id)
        {
            let note = self.mod_info.as_ref().map(|details| return details.edits.note.clone()).unwrap_or_default();
            self.set_mod_note(id, note);
        }
    }
}

/// A round mark of a colour, with a ring around it while it is chosen.
fn color_mark(ui: &mut egui::Ui, name: &str, color: Color32, is_chosen: bool) -> egui::Response
{
    let (area, response) = ui.allocate_exact_size(Vec2::splat(MARK_SIDE), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, is_chosen, name));
    let is_near = response.hovered() || response.has_focus();
    let near = ui.ctx().animate_bool_responsive(response.id, is_near || is_chosen);
    ui.painter().circle_filled(area.center(), egui::lerp(8.0..=9.0, near), color);
    if is_near || is_chosen
    {
        let ring = if is_chosen { colors(ui).text } else { colors(ui).faint };
        ui.painter().circle_stroke(area.center(), 12.0, Stroke::new(1.6_f32, ring));
    }
    let now = if is_chosen { "The mod has this colour" } else { "" };
    return response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::mods::COLOUR_MARK.named(name).now(now));
}
