//! The Completion tab: the save's own percentage beside the full checklist,
//! every category with its bar and counts, and its items by name.

use eframe::egui::{self, UiBuilder, vec2};
use self::item_cell::{ItemCell, Marking};
use self::listing::{ItemGroup, ListingRequest, grouping_to_show, listed_groups};
use super::super::san_andreas_mod_ui::{Checklist, ChecklistFilter, ChecklistGrouping, SanAndreasModUi, Wish};
use super::{CARD_VERTICAL_GAP, WIDE_FIELD_WIDTH};
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use super::state_marks::{progress_bar, share_of};
use crate::capabilities::progress::ProgressReport;
use crate::capabilities::world_map::MarkerState;

mod item_cell;
mod listing;
mod since;

const CATEGORY_ROW_HEIGHT: f32 = 26.0;
const CATEGORY_NAME_WIDTH: f32 = 270.0;
const CATEGORY_BAR_WIDTH: f32 = 160.0;
const CATEGORY_COUNT_WIDTH: f32 = 90.0;
const CATEGORY_SHARE_WIDTH: f32 = 70.0;
const SUMMARY_BAR_WIDTH: f32 = 220.0;

/// The narrowest column an item's name still reads well in.
const ITEM_COLUMN_WIDTH: f32 = 340.0;

/// How far the items stand in from their category.
const ITEM_INDENT: f32 = 20.0;

/// What the user clicked in the checklist, applied after it is drawn.
enum ChecklistAction
{
    Toggle(String),
    ShowOnMap { category: String, item: String },
    /// Open the save editor on the item's record.
    Edit { category: String, item: String },
    /// Keep the user's own mark for an item the save says nothing about.
    Mark { category: String, item: String, done: bool },
    /// Ask for an item to be `done` in the save.
    Want { category: String, item: String, done: bool, is_done: bool },
    /// The same for every item of a category that can be marked.
    WantAll { category: usize, done: bool },
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn completion_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        let install_root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &install_root);
        let shown = self.completion.checklist.as_ref().map(|checklist| return checklist.save.clone());
        self.save_picker(ui, &PickerStatus {
            shown: shown.as_ref(),
            is_loading: self.completion.is_loading(),
            reading: "Reading the save...",
        });
        self.save_marks_bar(ui);
        ui.separator();
        if let Some(error) = &self.completion.error
        {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let Some(checklist) = &self.completion.checklist else
        {
            return;
        };
        summary(ui, checklist);
        let history = match &self.save_panel.set
        {
            Some(Ok(history)) => history.as_ref(),
            Some(Err(_)) | None => None,
        };
        let from_since = self::since::since_before(ui, &mut self.completion.since, history);
        ui.add_space(CARD_VERTICAL_GAP);
        let is_placing = self.completion.is_placing();
        let search = self.completion.search.trim().to_lowercase();
        let is_known = match self.completion.grouping
        {
            ChecklistGrouping::Nearest => !checklist.players.is_empty(),
            ChecklistGrouping::Category | ChecklistGrouping::Area => !checklist.places.is_empty(),
        };
        let listed = grouping_to_show(self.completion.grouping, is_known, is_placing).map(|grouping| {
            return listed_groups(checklist, &ListingRequest { grouping, filter: self.completion.filter, search: &search });
        });
        let everything: Vec<String> =
            listed.iter().flatten().map(|group| return group.key.clone()).collect();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.completion.search)
                    .desired_width(WIDE_FIELD_WIDTH)
                    .hint_text("Search items, categories and districts"),
            );
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::ToDo, "To do");
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::All, "Everything");
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::Done, "Done");
            ui.separator();
            grouping_choice(ui, &mut self.completion.grouping, checklist, is_placing);
            ui.separator();
            if ui.button("Open all").clicked()
            {
                self.completion.expanded.extend(everything);
            }
            if ui.button("Close all").clicked()
            {
                self.completion.expanded.clear();
            }
        });
        ui.add_space(CARD_VERTICAL_GAP);
        let mut action = from_since;
        egui::ScrollArea::vertical()
            .id_salt("completion_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match &listed
                {
                    Some(listed) => action = self.checklist_groups(ui, checklist, listed).or(action.take()),
                    None =>
                    {
                        ui.weak("Reading from the game's files where the items are...");
                    }
                }
            });
        match action
        {
            None => {}
            Some(ChecklistAction::Toggle(category)) =>
            {
                if !self.completion.expanded.remove(&category)
                {
                    self.completion.expanded.insert(category);
                }
            }
            Some(ChecklistAction::ShowOnMap { category, item }) =>
            {
                let package = checklist.report.package.as_ref().map(|package| return package.id.clone());
                self.open_map_marker(format!("{}:{category}:{item}", package.unwrap_or_default()));
            }
            Some(ChecklistAction::Edit { category, item }) =>
            {
                let save = checklist.save.clone();
                self.open_save_editor_at(&save.place, &save.path, &WantedItem { category: &category, id: &item });
            }
            Some(ChecklistAction::Mark { category, item, done }) =>
            {
                if let Err(reason) = self.completion.mark(&category, &item, done)
                {
                    self.last_error = Some(reason);
                }
                self.map_panel.marks_changed();
            }
            Some(ChecklistAction::Want { category, item, done, is_done }) =>
            {
                let save = checklist.save.clone();
                self.completion.save_marks.want(&save, &category, &item, Wish { done, is_done });
            }
            Some(ChecklistAction::WantAll { category, done }) => self.want_category(category, done),
        }
    }

    /// Ask for a whole category to be done, or not done, in the save.
    fn want_category(&mut self, category: usize, done: bool)
    {
        let Some(checklist) = &self.completion.checklist else
        {
            return;
        };
        let (Some(definition), Some(report)) =
            (checklist.data.progress.categories.get(category), checklist.report.categories.get(category))
        else
        {
            return;
        };
        for (item, state) in definition.items.iter().zip(&report.item_states)
        {
            let key = (definition.id.clone(), item.id.clone());
            if let Some(is_done) = *state
                && !checklist.unmarkable.contains_key(&key)
            {
                self.completion.save_marks.want(&checklist.save, &definition.id, &item.id, Wish { done, is_done });
            }
        }
    }

    fn checklist_groups(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[ItemGroup]) -> Option<ChecklistAction>
    {
        let mut action = None;
        let is_searching = !self.completion.search.trim().is_empty();
        for group in groups
        {
            // A search opens what it found and hides the rest.
            if is_searching && group.items.is_empty()
            {
                continue;
            }
            let is_open = is_searching || groups.len() == 1 || self.completion.expanded.contains(&group.key);
            if group_row(ui, group, is_open)
            {
                action = Some(ChecklistAction::Toggle(group.key.clone()));
            }
            if !is_open
            {
                continue;
            }
            if let Some(clicked) = self.group_items(ui, checklist, group)
            {
                action = Some(clicked);
            }
            ui.add_space(CARD_VERTICAL_GAP);
        }
        return action;
    }

    fn group_items(&self, ui: &mut egui::Ui, checklist: &Checklist, group: &ItemGroup) -> Option<ChecklistAction>
    {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.add_space(ITEM_INDENT);
            ui.vertical(|ui| {
                if let Some(category) = group.category
                {
                    action = category_head(ui, checklist, category);
                }
                if group.items.is_empty()
                {
                    ui.weak(match self.completion.filter
                    {
                        ChecklistFilter::ToDo => "Nothing left to do here.",
                        ChecklistFilter::All => "There are no items here.",
                        ChecklistFilter::Done => "Nothing done here yet.",
                    });
                    return;
                }
                let columns = column_count(ui.available_width());
                // cast: allow the column count is a handful
                let width = ui.available_width() / columns as f32 - ui.spacing().item_spacing.x;
                for row in group.items.chunks(columns)
                {
                    ui.horizontal(|ui| {
                        for item in row
                        {
                            let cell = ItemCell {
                                item,
                                width,
                                is_mapped: checklist.mapped.contains(&item.category_id),
                                marking: self.marking(checklist, &item.category_id, &item.id, item.state),
                            };
                            if let Some(clicked) = cell.show(ui)
                            {
                                action = Some(clicked);
                            }
                        }
                    });
                }
            });
        });
        return action;
    }

    fn marking<'a>(&self, checklist: &'a Checklist, category: &str, item: &str, state: MarkerState) -> Marking<'a>
    {
        let marked = self.completion.marks.get(category, item);
        let is_counted_only = checklist
            .report
            .categories
            .iter()
            .any(|report| return report.id == category && report.unknown_reason.is_some());
        if !is_counted_only && (state == MarkerState::Unknown || marked.is_some())
        {
            return Marking::ByHand(marked);
        }
        return match checklist.unmarkable.get(&(category.to_string(), item.to_string()))
        {
            Some(reason) => Marking::Refused(reason),
            None => Marking::InSave { wanted: self.completion.save_marks.wanted(category, item) },
        };
    }
}

/// How the items are put together. By place needs the game's files.
fn grouping_choice(ui: &mut egui::Ui, choice: &mut ChecklistGrouping, checklist: &Checklist, is_placing: bool)
{
    ui.selectable_value(choice, ChecklistGrouping::Category, "By category");
    ui.add_enabled_ui(!checklist.places.is_empty(), |ui| {
        ui.selectable_value(choice, ChecklistGrouping::Area, "By district")
            .on_disabled_hover_text("The game's files give no places for this checklist");
    });
    ui.add_enabled_ui(!checklist.players.is_empty(), |ui| {
        ui.selectable_value(choice, ChecklistGrouping::Nearest, "Nearest first")
            .on_hover_text("Starting from where you saved")
            .on_disabled_hover_text("This save does not say where the player is");
    });
    if is_placing
    {
        ui.spinner().on_hover_text("Reading from the game's files where the items are");
    }
}

/// What stands above the items of one category.
fn category_head(ui: &mut egui::Ui, checklist: &Checklist, category: usize) -> Option<ChecklistAction>
{
    let report = checklist.report.categories.get(category)?;
    let definition = checklist.data.progress.categories.get(category)?;
    if let Some(reason) = &report.unknown_reason
    {
        ui.weak(format!("Not listed one by one: {reason}."));
    }
    let mut action = None;
    ui.horizontal(|ui| {
        let can_mark = |done: bool| {
            return definition.items.iter().zip(&report.item_states).any(|(item, state)| {
                let key = (definition.id.clone(), item.id.clone());
                return *state == Some(!done) && !checklist.unmarkable.contains_key(&key);
            });
        };
        ui.weak(if checklist.mapped.contains(&report.id)
        {
            "Click a name to see it on the map, or its box to mark it in the save."
        }
        else
        {
            "Click a box to mark the item in the save."
        });
        for (text, done) in [("Mark all done", true), ("Mark all not done", false)]
        {
            if can_mark(done) && ui.small_button(text).on_hover_text("Every item of this category that can be marked").clicked()
            {
                action = Some(ChecklistAction::WantAll { category, done });
            }
        }
    });
    return action;
}

/// How many item columns fit the width.
fn column_count(width: f32) -> usize
{
    let mut columns = 1usize;
    let mut taken = ITEM_COLUMN_WIDTH * 2.0;
    while taken <= width
    {
        columns = columns.saturating_add(1);
        taken += ITEM_COLUMN_WIDTH;
    }
    return columns;
}

/// The figures of the whole save.
fn summary(ui: &mut egui::Ui, checklist: &Checklist)
{
    let report = &checklist.report;
    let (done, total) = item_totals(report);
    egui::Grid::new("completion_summary").num_columns(3).show(ui, |ui| {
        if let (Some(game), Some(text)) = (&report.game_percent, report.game_percent_text())
        {
            ui.label("The game says").on_hover_text("The percentage the game itself shows for this save");
            let share = game.as_f64().unwrap_or(0.0) / 100.0;
            // cast: allow a share needs no more precision than f32
            progress_bar(ui, SUMMARY_BAR_WIDTH, share as f32);
            ui.strong(format!("{text}%"));
            ui.end_row();
        }
        ui.label("The whole checklist").on_hover_text("Every item listed below, whether or not the game counts it");
        progress_bar(ui, SUMMARY_BAR_WIDTH, share_of(done, total));
        ui.horizontal(|ui| {
            ui.strong(format!("{:.2}%", report.true_percent_by_item));
            ui.weak(format!("{done} of {total} items; {:.2}% as the average of the categories", report.true_percent_by_category));
        });
        ui.end_row();
    });
    if let Some(package) = &report.package
    {
        ui.weak(format!("Checklist from the package {} {}", package.id, package.version))
            .on_hover_text(&package.content_identity);
    }
}

fn item_totals(report: &ProgressReport) -> (usize, usize)
{
    let mut done = 0usize;
    let mut total = 0usize;
    for category in &report.categories
    {
        done = done.saturating_add(category.done);
        total = total.saturating_add(category.total);
    }
    return (done, total);
}

/// One group's line. Returns whether it was clicked.
fn group_row(ui: &mut egui::Ui, category: &ItemGroup, is_open: bool) -> bool
{
    let (row, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), CATEGORY_ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, &category.name);
    });
    let fill = if response.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
    ui.painter().rect_filled(row, 3.0, fill);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut line = ui.new_child(UiBuilder::new().max_rect(row.shrink2(vec2(6.0, 0.0))).layout(layout));
    line.style_mut().interaction.selectable_labels = false;
    line.label(if is_open { "⏷" } else { "⏵" });
    let cell = |line: &mut egui::Ui, width: f32, text: egui::RichText| {
        line.allocate_ui_with_layout(vec2(width, CATEGORY_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(text).truncate());
        });
    };
    cell(&mut line, CATEGORY_NAME_WIDTH, egui::RichText::new(&category.name).strong());
    progress_bar(&mut line, CATEGORY_BAR_WIDTH, share_of(category.done, category.total));
    cell(&mut line, CATEGORY_COUNT_WIDTH, egui::RichText::new(format!("{} of {}", category.done, category.total)));
    cell(&mut line, CATEGORY_SHARE_WIDTH, egui::RichText::new(format!("{:.2}%", category.percent)));
    line.add(egui::Label::new(egui::RichText::new(&category.left).weak()).truncate());
    return response.clicked();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn columns_follow_the_width_and_never_vanish()
    {
        assert_eq!(column_count(0.0), 1);
        assert_eq!(column_count(ITEM_COLUMN_WIDTH * 1.9), 1);
        assert_eq!(column_count(ITEM_COLUMN_WIDTH * 3.2), 3);
    }
}
