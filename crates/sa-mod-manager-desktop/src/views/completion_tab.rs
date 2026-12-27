//! The Completion tab: the save's own percentage beside the full checklist,
//! every category with its bar and counts, and its items by name.

use eframe::egui::{self, UiBuilder, vec2};
use self::controls::{ControlClick, Offered, ViewSettings, controls};
use self::item_cell::{ItemCell, Marking, items_to_mark};
use self::listing::{ItemGroup, ListedItem, ListingRequest, grouping_to_show, listed_groups};
use super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, ManagerWindow, Wish};
use super::CARD_VERTICAL_GAP;
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use super::state_marks::{progress_bar, share_of};
use crate::capabilities::world_map::MarkerState;

mod controls;
mod export;
mod history_chart;
mod item_cell;
mod listing;
mod since;
mod story_card;
mod summary;

const CATEGORY_ROW_HEIGHT: f32 = 26.0;
/// Below this a group's line has no room for its percentage.
const WIDE_ROW: f32 = 900.0;
/// What the arrow and the spaces of a group's line take.
const ROW_GAPS: f32 = 66.0;

/// How a group's line is shared out.
struct RowWidths
{
    name: f32,
    bar: f32,
    count: f32,
    /// `None` where the window is too narrow for the percentage.
    share: Option<f32>,
}

impl RowWidths
{
    fn of(width: f32) -> Self
    {
        // The end of the line is for what is left, in words.
        let (bar, count, share, left) = if width < WIDE_ROW
        {
            ((width * 0.13).clamp(60.0, 90.0), 75.0, None, (width * 0.25).clamp(100.0, 200.0))
        }
        else
        {
            (160.0, 90.0, Some(70.0), 260.0)
        };
        let name = (width - ROW_GAPS - bar - count - share.unwrap_or(0.0) - left).clamp(100.0, 480.0);
        return Self { name, bar, count, share };
    }
}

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
    /// The same for several items at once.
    WantAll { items: Vec<ItemToMark>, done: bool },
    /// List only these items, with every group open.
    List(ChecklistFilter),
}

/// An item that is to be marked, and how the save has it.
struct ItemToMark
{
    category: String,
    item: String,
    is_done: bool,
}

impl ManagerWindow
{
    pub(crate) fn completion_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        let install_root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &install_root);
        let shown = self.completion.checklist.as_ref().map(|checklist| return checklist.save.clone());
        kept_in_width(ui, |ui| {
            self.save_picker(ui, &PickerStatus {
                shown: shown.as_ref(),
                is_loading: self.completion.is_loading(),
                reading: "Reading the save...",
            });
            self.save_marks_bar(ui);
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
        self::summary::summary(ui, checklist);
        let history = match &self.save_panel.set
        {
            Some(Ok(history)) => history.as_ref(),
            Some(Err(_)) | None => None,
        };
        self::since::since_line(ui, &mut self.completion.since, history);
        ui.add_space(CARD_VERTICAL_GAP);
        let offered = Offered::by(checklist, self.completion.is_placing());
        let is_known = match self.completion.grouping
        {
            ChecklistGrouping::Nearest => offered.has_player,
            ChecklistGrouping::Category | ChecklistGrouping::Area => offered.has_places,
            ChecklistGrouping::Story => offered.has_story,
        };
        let grouping = grouping_to_show(self.completion.grouping, is_known, offered.is_placing);
        let search = self.completion.search.trim().to_lowercase();
        let counted_only = self.completion.counted_only && offered.tells_needed;
        let filter = self.completion.filter.where_told(offered.has_story);
        let listed = grouping.map(|grouping| {
            let request = ListingRequest { grouping, filter, counted_only, search: &search };
            return (grouping, listed_groups(checklist, &request));
        });
        let settings = ViewSettings {
            search: &mut self.completion.search,
            filter: &mut self.completion.filter,
            grouping: &mut self.completion.grouping,
            counted_only: &mut self.completion.counted_only,
        };
        let clicked = controls(ui, settings, &offered);
        ui.add_space(CARD_VERTICAL_GAP);
        let mut action = None;
        // The list borrows the whole panel, so these two are out of it meanwhile.
        let mut since = std::mem::take(&mut self.completion.since);
        let mut chart = std::mem::take(&mut self.completion.history);
        egui::ScrollArea::vertical()
            .id_salt("completion_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // What is searched for comes first.
                if search.is_empty()
                {
                    action = self::story_card::story_card(ui, checklist);
                    action = self::since::what_changed(ui, checklist, &since).or(action.take());
                    self::history_chart::progress_over_saves(ui, &mut chart, &mut since, checklist, history);
                    ui.add_space(CARD_VERTICAL_GAP);
                }
                match &listed
                {
                    Some((_, listed)) => action = self.checklist_groups(ui, checklist, listed).or(action.take()),
                    None =>
                    {
                        ui.weak("Reading from the game's files where the items are...");
                    }
                }
            });
        (self.completion.since, self.completion.history) = (since, chart);
        match (clicked, &listed)
        {
            (Some(ControlClick::OpenAll), Some((_, listed))) =>
            {
                self.completion.expanded.extend(listed.iter().map(|group| return group.key.clone()));
            }
            (Some(ControlClick::CloseAll), _) => self.completion.expanded.clear(),
            (Some(ControlClick::Export), Some((grouping, listed))) =>
            {
                let exported = self::export::exported_list(&self.completion, *grouping, checklist, listed);
                self.export_checklist(&exported);
                return;
            }
            (Some(ControlClick::OpenAll | ControlClick::Export), None) | (None, _) => {}
        }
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
            Some(ChecklistAction::List(filter)) =>
            {
                let groups = checklist.report.categories.iter().map(|category| return category.id.clone());
                self.completion.expanded.extend(groups);
                (self.completion.filter, self.completion.grouping) = (filter, ChecklistGrouping::Category);
                // The card counts everything, so nothing else may hide a part of it.
                self.completion.counted_only = false;
                self.completion.search.clear();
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
            Some(ChecklistAction::WantAll { items, done }) =>
            {
                for ItemToMark { category, item, is_done } in items
                {
                    self.completion.save_marks.want(&checklist.save, &category, &item, Wish { done, is_done });
                }
            }
        }
    }

    fn checklist_groups(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[ItemGroup]) -> Option<ChecklistAction>
    {
        let mut action = None;
        let is_searching = !self.completion.search.trim().is_empty();
        let filter = self.completion.filter.where_told(checklist.report.story.is_some());
        // What a search or the story picks is little: the groups without any of
        // it are hidden, and the others open where it is a handful.
        let is_picked = is_searching || filter.is_told_by_the_story();
        let opens_all = is_searching || matches!(filter, ChecklistFilter::Ending | ChecklistFilter::Missed);
        let is_shown = |group: &&ItemGroup| return !is_picked || !group.items.is_empty() || (is_searching && group.note.is_some());
        if is_picked && !groups.iter().any(|group| return is_shown(&group))
        {
            ui.weak(if is_searching { "Nothing is found." } else { nothing_listed(filter) });
        }
        for group in groups.iter().filter(is_shown)
        {
            let is_open = opens_all || groups.len() == 1 || self.completion.expanded.contains(&group.key);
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
        let drawn: Vec<(&ListedItem, Marking<'_>)> = group
            .items
            .iter()
            .take(group.drawn)
            .map(|item| return (item, self.marking(checklist, &item.category_id, &item.id, item.state)))
            .collect();
        ui.horizontal(|ui| {
            ui.add_space(ITEM_INDENT);
            ui.vertical(|ui| {
                if let Some(category) = group.category
                {
                    action = category_head(ui, checklist, category, &drawn);
                }
                if let Some(note) = &group.note
                {
                    ui.weak(format!("{note}."));
                }
                if group.items.is_empty()
                {
                    if group.note.is_some()
                    {
                        return;
                    }
                    ui.weak(nothing_listed(self.completion.filter.where_told(checklist.report.story.is_some())));
                    return;
                }
                let columns = column_count(ui.available_width());
                // cast: allow the column count is a handful
                let width = ui.available_width() / columns as f32 - ui.spacing().item_spacing.x;
                for row in drawn.chunks(columns)
                {
                    ui.horizontal(|ui| {
                        for (item, marking) in row
                        {
                            let cell = ItemCell {
                                item,
                                width,
                                is_mapped: checklist.mapped.contains(&item.category_id),
                                marking: *marking,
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

/// Draw the lines this tab shares with others. One that is wider than the
/// window is cut off there, and does not widen everything below it.
fn kept_in_width(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    let mut lines = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
    draw(&mut lines);
    let height = lines.min_rect().height();
    ui.allocate_space(vec2(ui.available_width(), height));
}

/// What stands above the items of one category.
fn category_head(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    category: usize,
    listed: &[(&ListedItem, Marking<'_>)],
) -> Option<ChecklistAction>
{
    let report = checklist.report.categories.get(category)?;
    if let Some(reason) = &report.unknown_reason
    {
        ui.weak(format!("Not listed one by one: {reason}."));
    }
    if listed.is_empty()
    {
        return None;
    }
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        let can_mark = listed.iter().any(|(_, marking)| return matches!(marking, Marking::InSave { .. }));
        ui.weak(match (checklist.mapped.contains(&report.id), can_mark)
        {
            (true, true) => "Click a name to see it on the map, or its box to mark it in the save.",
            (false, true) => "Click a box to mark the item in the save.",
            (true, false) => "Click a name to see it on the map. A box says why it cannot be marked in the save.",
            (false, false) => "A box says why the item cannot be marked in the save.",
        });
        for (text, done) in [("Mark all done", true), ("Mark all not done", false)]
        {
            let items = items_to_mark(listed, done);
            let reach = match items.len()
            {
                0 => continue,
                1 => "The 1 item listed here that this would change".to_string(),
                count => format!("The {count} items listed here that this would change"),
            };
            if ui.small_button(text).on_hover_text(reach).clicked()
            {
                action = Some(ChecklistAction::WantAll { items, done });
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
    let widths = RowWidths::of(row.width());
    cell(&mut line, widths.name, egui::RichText::new(&category.name).strong());
    progress_bar(&mut line, widths.bar, share_of(category.done, category.total));
    cell(&mut line, widths.count, egui::RichText::new(format!("{} of {}", category.done, category.total)));
    if let Some(share) = widths.share
    {
        cell(&mut line, share, egui::RichText::new(format!("{:.2}%", category.percent)));
    }
    line.add(egui::Label::new(&category.left).truncate());
    return response.clicked();
}

/// What stands where the list has nothing to show.
fn nothing_listed(filter: ChecklistFilter) -> &'static str
{
    return match filter
    {
        ChecklistFilter::ToDo => "Nothing left to do here.",
        ChecklistFilter::Now => "Nothing here can be done now.",
        ChecklistFilter::Ending => "Nothing that can be done now ends later in the story.",
        ChecklistFilter::Missed => "Nothing here is missed.",
        ChecklistFilter::All => "There are no items here.",
        ChecklistFilter::Done => "Nothing done here yet.",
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
    fn a_line_leaves_room_for_what_is_left_at_every_width()
    {
        for width in [460.0, 680.0, WIDE_ROW - 1.0, WIDE_ROW, 1280.0]
        {
            let widths = RowWidths::of(width);
            let taken = ROW_GAPS + widths.name + widths.bar + widths.count + widths.share.unwrap_or(0.0);
            assert!(width - taken >= 99.0, "{width}: {taken} taken");
            assert!(widths.name >= 130.0, "{width}: a name of {}", widths.name);
        }
    }
}
