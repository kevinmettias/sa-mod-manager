//! The search for a value of the running game: begin with what the game shows, change it in the game, and
//! narrow the places down until few are left.

use eframe::egui::{self, Label, RichText, Sense};
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{code_line_height, counted, text_field, thousands, titled_card, told};
use super::super::super::window::{EntryDraft, MOST_LISTED, MemoryPanelState, PlaceSide, ShownMemory};
use super::super::kinds::kind_picker;
use crate::theme;

const LIST_HEIGHT: f32 = 260.0;

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory, is_open: bool, can_change: bool)
{
    titled_card(ui, Icon::Search, &hints::FIND_VALUE, |ui| {
        if let Some(job) = &panel.searching
        {
            ui.horizontal(|ui| {
                ui.add(egui::ProgressBar::new(job.part_done()).desired_width(ui.available_width() - 100.0));
                if labeled_button(ui, Icon::Close, "Stop", Weight::Plain).explained(&hints::STOP_SEARCH).clicked()
                {
                    job.stop();
                }
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        if panel.is_grouping()
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(ui, "Looking for the values together"));
            });
            return;
        }
        let has_begun = panel.search.is_some();
        // One that is only looked at cannot be stopped either.
        panel.searches_still &= can_change;
        let mut asked: Option<(String, bool)> = None;
        let mut is_group_asked = false;
        let mut goes_back = false;
        ui.add_enabled_ui(is_open, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!has_begun, |ui| kind_picker(ui, "memory_search_kind", &mut panel.search_kind, &hints::KIND));
                let field = ui.add(text_field(&mut panel.search_text).hint_text("350, >5, 10..20").desired_width(ui.available_width())).explained(&hints::SOUGHT);
                if field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter)) && !panel.search_text.trim().is_empty()
                {
                    is_group_asked = !has_begun && panel.is_group_typed();
                    asked = (!is_group_asked).then(|| return (panel.search_text.clone(), !has_begun));
                }
            });
            if has_begun
            {
                ui.horizontal_wrapped(|ui| {
                    if labeled_button(ui, Icon::Search, "Is this now", Weight::Main).explained(&hints::IS_NOW).clicked() && !panel.search_text.trim().is_empty()
                    {
                        asked = Some((panel.search_text.clone(), false));
                    }
                    for (hint, condition) in [(&hints::ROSE, "up"), (&hints::FELL, "down"), (&hints::CHANGED, "changed"), (&hints::IS_THE_SAME, "same")]
                    {
                        if ui.button(hint.name).explained(hint).clicked()
                        {
                            asked = Some((condition.to_string(), false));
                        }
                    }
                    let steps = panel.search.as_ref().map_or(0, |search| return search.steps_back);
                    ui.add_enabled_ui(steps > 0, |ui| {
                        let why_not = if steps > 0 { "" } else { "No step was made yet." };
                        goes_back = labeled_button(ui, Icon::Undo, "One step back", Weight::Plain).explained(hints::STEP_BACK.refused(why_not)).clicked();
                    });
                    if labeled_button(ui, Icon::Close, "Begin anew", Weight::Plain).explained(&hints::BEGIN_ANEW).clicked()
                    {
                        panel.search = None;
                    }
                    ui.checkbox(&mut panel.against_first, "Compare with the first search").explained(&hints::AGAINST_FIRST);
                });
            }
            else
            {
                ui.horizontal_wrapped(|ui| {
                    if labeled_button(ui, Icon::Search, "Find", Weight::Main).explained(&hints::FIND).clicked() && !panel.search_text.trim().is_empty()
                    {
                        is_group_asked = panel.is_group_typed();
                        asked = (!is_group_asked).then(|| return (panel.search_text.clone(), true));
                    }
                    if ui.button("I do not know it").explained(&hints::UNKNOWN).clicked()
                    {
                        asked = Some(("unknown".to_string(), true));
                    }
                    ui.checkbox(&mut panel.looks_at_code, "Also what the game cannot change").explained(&hints::ALSO_FIXED);
                });
                told(ui, "Type what the game shows, change it in the game, and search again until few places are left. Several values that belong together are found at once: i32:100 f32:50 i32:350");
            }
            ui.add_enabled_ui(can_change, |ui| {
                let why_not = if can_change { "" } else { "The game may only be looked at now." };
                ui.checkbox(&mut panel.searches_still, "The game stands still while it is searched").explained(hints::SEARCH_STILL.refused(why_not));
            });
        });
        if goes_back
        {
            panel.step_back(ui.ctx());
            return;
        }
        if is_group_asked
        {
            let texts = panel.search_text.clone();
            panel.begin_group(ui.ctx(), &texts);
            return;
        }
        if let Some((text, is_first)) = asked
        {
            panel.begin_search(ui.ctx(), &text, is_first);
            return;
        }
        found_groups(ui, panel);
        found_places(ui, panel, shown);
    });
}

/// Where several values stand together. A click shows what else is in that structure.
fn found_groups(ui: &mut egui::Ui, panel: &mut MemoryPanelState)
{
    let Some(groups) = &panel.groups else
    {
        return;
    };
    ui.label(theme::strong(ui, if groups.is_empty() { "They stand together nowhere".to_string() } else { counted(groups.len(), "place", "places") }, theme::SMALL_SIZE));
    let mut goes_to = None;
    let area = egui::ScrollArea::vertical().id_salt("memory_groups").max_height(LIST_HEIGHT).min_scrolled_height(LIST_HEIGHT).auto_shrink([false, true]);
    let height = code_line_height(ui);
    area.show_rows(ui, height, groups.len(), |ui, rows| {
        for group in groups.get(rows).unwrap_or_default()
        {
            let values: Vec<String> = group.values.iter().map(|(text, offset)| return format!("{text} at +{offset:X}")).collect();
            let line = RichText::new(format!("{}   {}", group.place, values.join(", "))).monospace().size(theme::SMALL_SIZE);
            if ui.add(Label::new(line).truncate().sense(Sense::click())).explained(&hints::A_GROUP).clicked()
            {
                goes_to = Some(group.place.clone());
            }
        }
    });
    if let Some(place) = goes_to
    {
        panel.place = place;
        panel.place_side = PlaceSide::Around;
        panel.ask_about_place(ui.ctx(), false);
    }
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
    let area = egui::ScrollArea::vertical().id_salt("memory_found").max_height(LIST_HEIGHT).min_scrolled_height(LIST_HEIGHT).auto_shrink([false, true]);
    area.show_rows(ui, ICON_BUTTON_SIDE, search.places.len(), |ui, rows| {
        for index in rows
        {
            let Some(found) = search.places.get(index) else
            {
                continue;
            };
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Plus, &hints::ADD_FOUND).clicked()
                {
                    draft = Some(EntryDraft { at: found.place.clone(), kind: search.kind.clone(), ..EntryDraft::default() });
                }
                let value = shown.looked_at.get(index).cloned().flatten().unwrap_or_else(|| return "\u{2013}".to_string());
                let line = RichText::new(format!("{}  =  {value}", found.place)).monospace().size(theme::SMALL_SIZE);
                if ui.add(Label::new(line).truncate().sense(Sense::click())).explained(hints::A_PLACE.now(format!("Its address is {:X}.", found.at))).clicked()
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
