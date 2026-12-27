//! How far the save is, on the Overview: the whole of it, what can be played
//! next, and what is nearly finished.

use eframe::egui::{self, vec2};
use super::super::super::state::UiTab;
use super::super::super::window::{Checklist, ManagerWindow};
use super::super::cards::{card, heading, overline};
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::progress_marks::{figure_ring, progress_bar, share_of};
use crate::capabilities::progress::{CategoryProgress, PartState};
use crate::theme::{self, colors};

const RING_SIDE: f32 = 116.0;

/// How many missions, and how many categories, are named.
const MISSIONS_NAMED: usize = 4;
const CATEGORIES_NAMED: usize = 5;

/// The categories that are begun and not finished, the nearest to its end first.
fn nearly_done(categories: &[CategoryProgress]) -> Vec<&CategoryProgress>
{
    let mut begun: Vec<&CategoryProgress> = categories.iter().filter(|category| return category.done > 0 && category.done < category.total).collect();
    begun.sort_by(|left, right| return share_of(right.done, right.total).total_cmp(&share_of(left.done, left.total)));
    begun.truncate(CATEGORIES_NAMED);
    return begun;
}

/// The missions that can be played now, and how many more there are.
fn playable(checklist: &Checklist) -> (Vec<&str>, usize)
{
    let parts = checklist.report.story.iter().flat_map(|story| return &story.parts).filter(|part| return part.state == PartState::Current);
    let names: Vec<&str> = parts.flat_map(|part| return &part.next).map(|item| return item.name.as_str()).collect();
    let more = names.len().saturating_sub(MISSIONS_NAMED);
    return (names.into_iter().take(MISSIONS_NAMED).collect(), more);
}

impl ManagerWindow
{
    pub(super) fn progress_card(&mut self, ui: &mut egui::Ui)
    {
        let root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &root);
        let name = self.completion.checklist.as_ref().map(|checklist| return self.name_of_shown(&checklist.save));
        self.save_titles.read_wanted(ui.ctx(), &root);
        let has_map_below = self.has_land_to_show();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| heading(ui, Icon::Completion, "Your progress"));
            let Some(checklist) = &self.completion.checklist else
            {
                if self.completion.is_loading()
                {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted(ui, "Reading the save\u{2026}"));
                    });
                    return;
                }
                let told = self.completion.error.clone().unwrap_or_else(|| return "There is no save to read yet.".to_string());
                ui.add(egui::Label::new(theme::muted(ui, told)).wrap());
                return;
            };
            progress_figures(ui, checklist, &name.unwrap_or_default());
            next_missions(ui, checklist);
            unfinished(ui, checklist);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if labeled_button(ui, Icon::Completion, "Open the checklist", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Completion;
                }
                if !has_map_below && labeled_button(ui, Icon::Map, "Open the map", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Map;
                }
            });
        });
    }
}

fn progress_figures(ui: &mut egui::Ui, checklist: &Checklist, save_name: &str)
{
    let report = &checklist.report;
    let done: usize = report.categories.iter().map(|category| return category.done).sum();
    let total: usize = report.categories.iter().map(|category| return category.total).sum();
    ui.horizontal(|ui| {
        figure_ring(ui, RING_SIDE, share_of(done, total), &format!("{:.1}%", report.true_percent_by_item), "complete");
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(theme::strong(ui, done.to_string(), theme::DISPLAY_SIZE));
                ui.label(egui::RichText::new(format!("of {total}")).color(colors(ui).muted));
            });
            if let Some(text) = report.game_percent_text()
            {
                ui.label(theme::muted(ui, format!("The game itself says {text}%")));
            }
            ui.add(egui::Label::new(theme::muted(ui, save_name)).truncate()).on_hover_text(checklist.save.place.describe());
        });
    });
}

fn next_missions(ui: &mut egui::Ui, checklist: &Checklist)
{
    let (names, more) = playable(checklist);
    if names.is_empty()
    {
        return;
    }
    ui.add_space(4.0);
    overline(ui, "You can play next");
    let names = names.join(", ");
    let text = if more == 0 { names } else { format!("{names} and {more} more") };
    ui.add(egui::Label::new(text).wrap());
}

fn unfinished(ui: &mut egui::Ui, checklist: &Checklist)
{
    let categories = nearly_done(&checklist.report.categories);
    if categories.is_empty()
    {
        return;
    }
    ui.add_space(4.0);
    overline(ui, "Nearest to done");
    for category in categories
    {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 18.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(theme::muted(ui, format!("{} of {}", category.done, category.total)));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(&category.name).truncate());
            });
        });
        progress_bar(ui, ui.available_width(), share_of(category.done, category.total));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn category(name: &str, done: usize, total: usize) -> CategoryProgress
    {
        return CategoryProgress {
            id: name.to_string(),
            name: name.to_string(),
            done,
            missing: total.saturating_sub(done),
            unknown: 0,
            total,
            percent: 0.0,
            count: None,
            unknown_reason: None,
            not_counted: None,
            missing_items: Vec::new(),
            unknown_items: Vec::new(),
            left_out_items: Vec::new(),
            marked_by_hand: Vec::new(),
            item_states: Vec::new(),
        };
    }

    #[test]
    fn what_is_begun_is_listed_with_the_nearest_to_its_end_first()
    {
        let all = [category("tags", 10, 100), category("races", 0, 27), category("missions", 18, 26), category("gyms", 3, 3)];
        let names: Vec<&str> = nearly_done(&all).iter().map(|category| return category.name.as_str()).collect();
        assert_eq!(names, ["missions", "tags"]);
    }
}
