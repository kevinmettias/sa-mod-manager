//! The Completion tab: the save's own percentage beside the full checklist,
//! every category with its bar and counts, and its items by name.

use eframe::egui::{self, UiBuilder, vec2};
use super::super::san_andreas_mod_ui::{Checklist, ChecklistFilter, SanAndreasModUi};
use super::{CARD_VERTICAL_GAP, WIDE_FIELD_WIDTH};
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use super::state_marks::{checklist_icon, progress_bar, share_of};
use crate::capabilities::progress::ProgressReport;
use crate::capabilities::world_map::MarkerState;

const CATEGORY_ROW_HEIGHT: f32 = 26.0;
const CATEGORY_NAME_WIDTH: f32 = 270.0;
const CATEGORY_BAR_WIDTH: f32 = 160.0;
const CATEGORY_COUNT_WIDTH: f32 = 90.0;
const CATEGORY_SHARE_WIDTH: f32 = 70.0;
const SUMMARY_BAR_WIDTH: f32 = 220.0;

/// The narrowest column an item's name still reads well in.
const ITEM_COLUMN_WIDTH: f32 = 290.0;
const ITEM_ROW_HEIGHT: f32 = 20.0;

/// The room a mark button needs at the end of an item.
const MARK_BUTTONS_WIDTH: f32 = 130.0;

/// How far the items stand in from their category.
const ITEM_INDENT: f32 = 20.0;

/// What the user clicked in the checklist, applied after it is drawn.
enum ChecklistAction
{
    Toggle(String),
    ShowOnMap { category: String, item: String },
    /// Open the save editor on the item's record.
    Edit { category: String, item: String },
    Mark { category: String, item: String, done: bool },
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
        ui.add_space(CARD_VERTICAL_GAP);
        let everything: Vec<String> =
            checklist.report.categories.iter().map(|category| return category.id.clone()).collect();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.completion.search)
                    .desired_width(WIDE_FIELD_WIDTH)
                    .hint_text("Search items"),
            );
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::ToDo, "To do");
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::All, "Everything");
            ui.selectable_value(&mut self.completion.filter, ChecklistFilter::Done, "Done");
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
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("completion_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                action = self.checklist_categories(ui, checklist);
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
                let path = checklist.save.path.clone();
                self.open_save_editor_at(&path, &WantedItem { category: &category, id: &item });
            }
            Some(ChecklistAction::Mark { category, item, done }) =>
            {
                if let Err(reason) = self.completion.mark(&category, &item, done)
                {
                    self.last_error = Some(reason);
                }
                self.map_panel.marks_changed();
            }
        }
    }

    fn checklist_categories(&self, ui: &mut egui::Ui, checklist: &Checklist) -> Option<ChecklistAction>
    {
        let mut action = None;
        let wanted = self.completion.search.trim().to_lowercase();
        for (index, category) in checklist.report.categories.iter().enumerate()
        {
            let items = self.listed_items(checklist, index, &wanted);
            // A search opens what it found and hides the rest.
            if !wanted.is_empty() && items.is_empty()
            {
                continue;
            }
            let is_open = !wanted.is_empty() || self.completion.expanded.contains(&category.id);
            if category_row(ui, checklist, index, is_open)
            {
                action = Some(ChecklistAction::Toggle(category.id.clone()));
            }
            if !is_open
            {
                continue;
            }
            if let Some(clicked) = self.category_items(ui, checklist, index, &items)
            {
                action = Some(clicked);
            }
            ui.add_space(CARD_VERTICAL_GAP);
        }
        return action;
    }

    /// The items of one category that the filter and the search let through,
    /// each with its state.
    fn listed_items(&self, checklist: &Checklist, category: usize, wanted: &str) -> Vec<ListedItem>
    {
        let (Some(definition), Some(report)) = (
            checklist.data.progress.categories.get(category),
            checklist.report.categories.get(category),
        ) else
        {
            return Vec::new();
        };
        let whole_category = !wanted.is_empty() && definition.name.to_lowercase().contains(wanted);
        let mut listed = Vec::new();
        for (index, item) in definition.items.iter().enumerate()
        {
            let state = match report.item_states.get(index).copied().flatten()
            {
                Some(true) => MarkerState::Done,
                Some(false) => MarkerState::Missing,
                None => MarkerState::Unknown,
            };
            let is_wanted = match self.completion.filter
            {
                ChecklistFilter::ToDo => state != MarkerState::Done,
                ChecklistFilter::All => true,
                ChecklistFilter::Done => state == MarkerState::Done,
            };
            let is_found = wanted.is_empty() || whole_category || item.name.to_lowercase().contains(wanted);
            if is_wanted && is_found
            {
                listed.push(ListedItem { id: item.id.clone(), name: item.name.clone(), state });
            }
        }
        return listed;
    }

    fn category_items(
        &self,
        ui: &mut egui::Ui,
        checklist: &Checklist,
        category: usize,
        items: &[ListedItem],
    ) -> Option<ChecklistAction>
    {
        let report = checklist.report.categories.get(category)?;
        let is_mapped = checklist.mapped.contains(&report.id);
        let can_mark = report.unknown_reason.is_none();
        let mut action = None;
        ui.horizontal(|ui| {
            ui.add_space(ITEM_INDENT);
            ui.vertical(|ui| {
                if let Some(reason) = &report.unknown_reason
                {
                    ui.weak(format!("Not listed one by one: {reason}."));
                }
                if items.is_empty()
                {
                    ui.weak(match self.completion.filter
                    {
                        ChecklistFilter::ToDo => "Nothing left to do here.",
                        ChecklistFilter::All => "This category has no items.",
                        ChecklistFilter::Done => "Nothing done here yet.",
                    });
                    return;
                }
                ui.weak(if is_mapped
                {
                    "Click an item to see it on the map, or right-click it to find it in the save."
                }
                else
                {
                    "Right-click an item to find it in the save."
                });
                let columns = column_count(ui.available_width());
                // cast: allow the column count is a handful
                let width = ui.available_width() / columns as f32 - ui.spacing().item_spacing.x;
                for row in items.chunks(columns)
                {
                    ui.horizontal(|ui| {
                        for item in row
                        {
                            let cell = ItemCell {
                                item,
                                width,
                                is_mapped,
                                marked: self.completion.marks.get(&report.id, &item.id),
                                can_mark,
                            };
                            if let Some(clicked) = cell.show(ui, &report.id)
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
}

/// One item as the checklist lists it.
struct ListedItem
{
    id: String,
    name: String,
    state: MarkerState,
}

struct ItemCell<'a>
{
    item: &'a ListedItem,
    width: f32,
    is_mapped: bool,
    /// The user's own mark, for an item the save says nothing about.
    marked: Option<bool>,
    can_mark: bool,
}

impl ItemCell<'_>
{
    fn show(&self, ui: &mut egui::Ui, category: &str) -> Option<ChecklistAction>
    {
        let mut action = None;
        let has_buttons = self.can_mark && (self.item.state == MarkerState::Unknown || self.marked.is_some());
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(self.width, ITEM_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(self.width);
            checklist_icon(ui, self.item.state);
            let room = if has_buttons { ui.available_width() - MARK_BUTTONS_WIDTH } else { ui.available_width() };
            let label = egui::Label::new(&self.item.name).truncate().selectable(false).sense(egui::Sense::click());
            let name = ui
                .allocate_ui_with_layout(vec2(room, ITEM_ROW_HEIGHT), layout, |ui| return ui.add(label))
                .inner;
            let name = if self.is_mapped { name.on_hover_cursor(egui::CursorIcon::PointingHand) } else { name };
            let show_on_map = || return ChecklistAction::ShowOnMap {
                category: category.to_string(),
                item: self.item.id.clone(),
            };
            if self.is_mapped && name.clicked()
            {
                action = Some(show_on_map());
            }
            name.context_menu(|ui| {
                if self.is_mapped && ui.button("Show on the map").clicked()
                {
                    action = Some(show_on_map());
                    ui.close_menu();
                }
                if ui.button("Open in the save editor").clicked()
                {
                    action = Some(ChecklistAction::Edit {
                        category: category.to_string(),
                        item: self.item.id.clone(),
                    });
                    ui.close_menu();
                }
            });
            if has_buttons
            {
                for (text, done) in [("done", true), ("missing", false)]
                {
                    let is_chosen = self.marked == Some(done);
                    let button = ui
                        .selectable_label(is_chosen, text)
                        .on_hover_text("The save does not record this item. Mark it yourself.");
                    if button.clicked()
                    {
                        action = Some(ChecklistAction::Mark {
                            category: category.to_string(),
                            item: self.item.id.clone(),
                            done,
                        });
                    }
                }
            }
        });
        return action;
    }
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

/// One category's line. Returns whether it was clicked.
fn category_row(ui: &mut egui::Ui, checklist: &Checklist, index: usize, is_open: bool) -> bool
{
    let Some(category) = checklist.report.categories.get(index) else
    {
        return false;
    };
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
    line.add(egui::Label::new(egui::RichText::new(left_over(category.missing, category.unknown, category.unknown_reason.as_deref())).weak()).truncate());
    return response.clicked();
}

/// What a category still misses, in words.
fn left_over(missing: usize, unknown: usize, unknown_reason: Option<&str>) -> String
{
    if let Some(reason) = unknown_reason
    {
        return reason.to_string();
    }
    return match (missing, unknown)
    {
        (0, 0) => "complete".to_string(),
        (missing, 0) => format!("{missing} missing"),
        (0, unknown) => format!("{unknown} not recorded in the save"),
        (missing, unknown) => format!("{missing} missing, {unknown} not recorded in the save"),
    };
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

    #[test]
    fn a_category_says_in_words_what_is_left()
    {
        assert_eq!(left_over(0, 0, None), "complete");
        assert_eq!(left_over(4, 0, None), "4 missing");
        assert_eq!(left_over(4, 2, None), "4 missing, 2 not recorded in the save");
        assert_eq!(left_over(0, 9, Some("the save stores only a count")), "the save stores only a count");
    }
}
