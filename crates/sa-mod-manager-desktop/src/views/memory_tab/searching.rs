//! The search for a value of the running game: begin with what the game shows, change it in the game, and
//! narrow the places down until few are left.

use eframe::egui::{self, Label, RichText, Sense};
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{text_field, thousands, titled_card, told};
use super::super::super::window::{EntryDraft, MOST_LISTED, MemoryPanelState, ShownMemory};
use super::super::kinds::kind_picker;
use crate::theme;

const LIST_HEIGHT: f32 = 260.0;
const LINE_HEIGHT: f32 = 24.0;

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory, is_open: bool)
{
    titled_card(ui, Icon::Search, "Find a value", |ui| {
        if let Some(job) = &panel.searching
        {
            ui.horizontal(|ui| {
                ui.add(egui::ProgressBar::new(job.part_done()).desired_width(ui.available_width() - 100.0));
                if labeled_button(ui, Icon::Close, "Stop", Weight::Plain).clicked()
                {
                    job.stop();
                }
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let has_begun = panel.search.is_some();
        let mut asked: Option<(String, bool)> = None;
        ui.add_enabled_ui(is_open, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!has_begun, |ui| kind_picker(ui, "memory_search_kind", &mut panel.search_kind));
                let field = ui.add(text_field(&mut panel.search_text).hint_text("350, >5, 10..20").desired_width(ui.available_width()));
                if field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter)) && !panel.search_text.trim().is_empty()
                {
                    asked = Some((panel.search_text.clone(), !has_begun));
                }
            });
            if has_begun
            {
                ui.horizontal_wrapped(|ui| {
                    if labeled_button(ui, Icon::Search, "Is this now", Weight::Main).clicked() && !panel.search_text.trim().is_empty()
                    {
                        asked = Some((panel.search_text.clone(), false));
                    }
                    for (words, condition) in [("Rose", "up"), ("Fell", "down"), ("Changed", "changed"), ("Is the same", "same")]
                    {
                        if ui.button(words).clicked()
                        {
                            asked = Some((condition.to_string(), false));
                        }
                    }
                    if labeled_button(ui, Icon::Undo, "Begin anew", Weight::Plain).clicked()
                    {
                        panel.search = None;
                    }
                });
            }
            else
            {
                ui.horizontal_wrapped(|ui| {
                    if labeled_button(ui, Icon::Search, "Find", Weight::Main).clicked() && !panel.search_text.trim().is_empty()
                    {
                        asked = Some((panel.search_text.clone(), true));
                    }
                    if ui.button("I do not know it").on_hover_text("Begin with every place, and narrow them down by how the value changes").clicked()
                    {
                        asked = Some(("unknown".to_string(), true));
                    }
                    ui.checkbox(&mut panel.looks_at_code, "Also what the game cannot change");
                });
                told(ui, "Type what the game shows, change it in the game, and search again until few places are left");
            }
        });
        if let Some((text, is_first)) = asked
        {
            panel.begin_search(ui.ctx(), &text, is_first);
            return;
        }
        found_places(ui, panel, shown);
    });
}

fn found_places(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory)
{
    let Some(search) = &panel.search else
    {
        return;
    };
    if search.is_everything
    {
        ui.label(theme::muted(ui, "Every place is remembered. Change the value in the game, then say how it changed"));
        return;
    }
    let listed = if search.count > MOST_LISTED as u64 { format!(", the first {MOST_LISTED} are listed") } else { String::new() };
    ui.label(theme::strong(ui, format!("{} places{listed}", thousands(usize::try_from(search.count).unwrap_or(usize::MAX))), theme::SMALL_SIZE));
    let mut draft = None;
    let mut goes_to = None;
    let area = egui::ScrollArea::vertical().id_salt("memory_found").max_height(LIST_HEIGHT).auto_shrink([false, true]);
    area.show_rows(ui, LINE_HEIGHT, search.places.len(), |ui, rows| {
        for index in rows
        {
            let Some(found) = search.places.get(index) else
            {
                continue;
            };
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Plus, "Add it to the table").clicked()
                {
                    draft = Some(EntryDraft { at: found.place.clone(), kind: search.kind.clone(), ..EntryDraft::default() });
                }
                let value = shown.looked_at.get(index).cloned().flatten().unwrap_or_else(|| return "\u{2013}".to_string());
                let line = RichText::new(format!("{}  =  {value}", found.place)).monospace().size(theme::SMALL_SIZE);
                if ui.add(Label::new(line).truncate().sense(Sense::click())).on_hover_text(format!("{:X}", found.at)).clicked()
                {
                    goes_to = Some(found.place.clone());
                }
            });
        }
    });
    if let Some(draft) = draft
    {
        panel.draft = Some(draft);
    }
    if let Some(place) = goes_to
    {
        panel.place = place;
    }
}
