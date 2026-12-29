//! An opened list whose items have names: in columns, under headings that say when they can
//! be done, and with everything that stands behind the names at the same edges.

use eframe::egui::{self, vec2};
use std::collections::HashSet;
use super::{ChecklistAction, section_head};
use super::bunch::ListRow;
use super::group_cards::columns_in;
use super::item_cell::PART_GAP;
use super::item_table::{ItemTable, RowWidths, ample_width, enough_width, whole_width};
use super::sections::Section;
use super::super::hint::Explained;
use super::super::hints;
use super::super::super::theme;

/// The narrowest column an item's name still reads well in.
pub(super) const ITEM_COLUMN_WIDTH: f32 = 330.0;
const ITEM_COLUMN_GAP: f32 = 24.0;

/// Names that are all short have narrower columns, but none narrower than this.
const LEAST_ITEM_COLUMN: f32 = 170.0;

/// A list of so many rows is seen as a whole, and needs no more columns.
const SHORT_LIST: usize = 14;

/// A list that can do with less room than there is keeps so much more than it needs, for
/// the gaps between what stands behind the names.
const SLACK: f32 = 24.0;

/// Beside the words of a heading: its sign, and how many it stands for.
const HEAD_ENDS: f32 = 74.0;

/// The rows of the list, and how much room they ask for.
pub(super) struct NamedList<'c>
{
    sections: Vec<(Section, Vec<ListRow<'c>>)>,
    needs: Needs,
}

struct Needs
{
    rows: Vec<RowWidths>,
    /// How many rows each section has.
    lengths: Vec<usize>,
    /// The widest row that stands for several things at one spot; zero without any.
    spots: f32,
    /// The widest heading.
    heads: f32,
}

impl Needs
{
    /// How many columns the list stands in, and how wide one of them is. It has more of them
    /// the shorter the names are. What is short anyway has fewer, and tells everything.
    fn columns_in(&self, room: f32) -> (usize, f32)
    {
        let whole = columns_in(room, whole_width(&self.rows).max(self.spots).max(LEAST_ITEM_COLUMN), ITEM_COLUMN_GAP);
        let height: usize = self.lengths.iter().map(|rows| return rows.div_ceil(whole.0.max(1))).sum();
        if height <= SHORT_LIST
        {
            return whole;
        }
        let enough = enough_width(&self.rows).max(self.spots).clamp(LEAST_ITEM_COLUMN, ITEM_COLUMN_WIDTH);
        return columns_in(room, enough, ITEM_COLUMN_GAP);
    }

    /// How much of the room the list makes use of: what a single column that tells nearly
    /// everything leaves free is no good to it.
    fn used_of(&self, room: f32) -> f32
    {
        let (columns, width) = self.columns_in(room);
        // The row of a spot names as many of its things as there is room for.
        if columns > 1 || self.spots > 0.0
        {
            return room;
        }
        return (ample_width(&self.rows) + SLACK).min(width).max(self.heads).min(room);
    }
}

impl<'c> NamedList<'c>
{
    pub(super) fn of(ui: &egui::Ui, sections: Vec<(Section, Vec<ListRow<'c>>)>) -> Self
    {
        let rows = || return sections.iter().flat_map(|(_, rows)| return rows);
        let head = |section: &Section| {
            let words = theme::strong(ui, &section.head.as_ref()?.text, theme::SMALL_SIZE);
            let galley = egui::WidgetText::from(words).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
            return Some(galley.size().x + HEAD_ENDS);
        };
        let needs = Needs {
            rows: rows().filter_map(|row| return row.widths(ui)).collect(),
            lengths: sections.iter().map(|(_, rows)| return rows.len()).collect(),
            spots: rows().filter(|row| return matches!(row, ListRow::Bunch(_))).map(|row| return row.width_of_name(ui)).fold(0.0, f32::max),
            heads: sections.iter().filter_map(|(section, _)| return head(section)).fold(0.0, f32::max),
        };
        return Self { sections, needs };
    }

    /// The room that the list cannot do without: for the names, and the numbers behind them.
    pub(super) fn least_width(&self, ui: &egui::Ui) -> f32
    {
        return self.sections.iter().flat_map(|(_, rows)| return rows).map(|row| return row.width_of_name(ui)).fold(0.0, f32::max);
    }

    /// How much of this room it makes use of.
    pub(super) fn used_of(&self, room: f32) -> f32
    {
        return self.needs.used_of(room);
    }

    /// Returns the category and the item of what is in sight as well.
    pub(super) fn show(self, ui: &mut egui::Ui) -> (Option<ChecklistAction>, HashSet<(&'c str, &'c str)>)
    {
        let mut action = None;
        let mut in_sight = HashSet::new();
        ui.spacing_mut().item_spacing = vec2(PART_GAP, 1.0);
        let (columns, width) = self.needs.columns_in(ui.available_width());
        // All columns and all sections have the same edges.
        let table = ItemTable::of(&self.needs.rows, width);
        for (section, mut rows) in self.sections
        {
            if let Some(head) = &section.head
            {
                section_head(ui, head, section.items.len());
            }
            if rows.is_empty()
            {
                ui.weak("Not drawn here. A search or a filter brings them up, and the export has them all.").explained(&hints::completion::NOT_DRAWN);
            }
            rows.iter_mut().for_each(|row| row.set_width(width));
            // Down each column, as a list is read.
            let height = rows.len().div_ceil(columns);
            for index in 0..height
            {
                let line = ui.horizontal(|ui| {
                    for (column, row) in rows.iter().skip(index).step_by(height).enumerate()
                    {
                        if column > 0
                        {
                            ui.add_space(ITEM_COLUMN_GAP - PART_GAP);
                        }
                        action = row.show(ui, &table).or(action.take());
                    }
                });
                if ui.is_rect_visible(line.response.rect)
                {
                    let items = rows.iter().skip(index).step_by(height).flat_map(ListRow::items);
                    in_sight.extend(items.map(|item| return (item.category_id.as_str(), item.id.as_str())));
                }
            }
        }
        return (action, in_sight);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::item_table::COLUMN_GAP;

    /// So many rows of 514 points each, when they tell everything.
    fn needs(rows: usize) -> Needs
    {
        let row = RowWidths { name: 200.0, words: [0.0, 0.0, 100.0, 0.0, 108.0], numbers: [0.0, 0.0, 50.0] };
        return Needs { rows: vec![row; rows], lengths: vec![rows], spots: 0.0, heads: 260.0 };
    }

    #[test]
    fn a_short_list_tells_everything_and_a_long_one_has_more_columns()
    {
        assert_eq!((needs(20).columns_in(1060.0).0, needs(60).columns_in(1060.0).0), (2, 3));
        assert_eq!(needs(1).columns_in(300.0), (1, 300.0), "never less than one");
    }

    #[test]
    fn a_single_column_gives_away_what_it_cannot_use()
    {
        let used = |needs: Needs, room: f32| return needs.used_of(room);
        assert_eq!(used(needs(5), 900.0), 200.0 + 100.0 + 108.0 + 50.0 + 3.0 * COLUMN_GAP + SLACK);
        assert_eq!(used(needs(5), 400.0), 400.0, "it has no more than there is");
        assert_eq!(used(needs(60), 1060.0), 1060.0, "columns beside each other take all of it");
        assert_eq!(used(Needs { heads: 700.0, ..needs(5) }, 900.0), 700.0, "a long heading is to be read as well");
        assert_eq!(used(Needs { spots: 300.0, ..needs(5) }, 900.0), 900.0, "what lies at one spot is named as far as there is room");
    }
}
