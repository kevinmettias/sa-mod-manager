//! An opened list whose items have names: in columns, under headings that say when they can
//! be done, and with everything that stands behind the names at the same edges.

use eframe::egui::{self, vec2};
use std::collections::HashSet;
use crate::capabilities::progress::Facts;
use super::{ChecklistAction, section_head};
use super::bunch::ListRow;
use super::group_cards::columns_in;
use super::item_cell::PART_GAP;
use super::item_table::{ItemTable, RowWidths, ample_width, enough_width, whole_width};
use super::sections::Section;
use super::shared_facts::{beside_heading, shared_facts};
use super::super::hint::Explained;
use super::super::hints;
use super::super::super::theme;
use super::super::super::window::VenueGoods;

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

/// From so many rows on, those whose names begin alike stand under a heading that says it.
const LEAST_PARTED: usize = 20;

/// Such a heading has so many rows at least, taken over all of them. With fewer the list
/// would be headings more than names.
const LEAST_OF_ONE: usize = 5;

/// The rows of the list, and how much room they ask for.
pub(super) struct NamedList<'c>
{
    sections: Vec<(Section, Vec<Family<'c>>)>,
    needs: Needs,
}

/// Rows of a section that have a heading of their own: all that is for sale in one shop.
struct Family<'c>
{
    /// None where the rows have only the heading of their section.
    title: Option<&'c str>,
    /// Where to go for all of them.
    told: Option<String>,
    /// The first of them, where one place on the map has them all.
    sold: Option<(&'c str, &'c str)>,
    /// Where the nearest such place is.
    nearest: Option<&'c str>,
    rows: Vec<ListRow<'c>>,
}

impl<'c> Family<'c>
{
    fn of(title: Option<&'c str>, rows: Vec<ListRow<'c>>) -> Self
    {
        return Self { title, told: None, sold: None, nearest: None, rows };
    }
}

/// The rows gathered by what their names begin with, or else by the shop that has them. Those that begin like no other come
/// first, for below a heading they would seem to belong to it. A list whose names go back
/// and forth, like that of the missions of several people, has an order that says more, and
/// stays as it is.
fn families<'c>(rows: Vec<ListRow<'c>>, of_list: &Facts, venues: &'c VenueGoods) -> Vec<Family<'c>>
{
    let heading = |row: &ListRow<'c>| return row.beginning().or_else(|| return venues.place_for_all(keys_of(row)));
    let titles: HashSet<&str> = rows.iter().filter_map(heading).collect();
    let titled = rows.iter().filter(|row| return heading(row).is_some()).count();
    let runs = rows.chunk_by(|one, other| return heading(one) == heading(other)).count();
    let is_parted = titles.len() > 1
        && rows.len() >= LEAST_PARTED
        && titled.saturating_mul(2) >= rows.len()
        && titled >= titles.len().saturating_mul(LEAST_OF_ONE)
        && runs <= titles.len().saturating_mul(2);
    if !is_parted
    {
        return vec![Family::of(None, rows)];
    }
    let mut families = vec![Family::of(None, Vec::new())];
    for row in rows
    {
        let title = heading(&row);
        let row = if let Some(beginning) = row.beginning() { row.titled(beginning) } else { row };
        match families.iter_mut().find(|family| return family.title == title)
        {
            Some(family) => family.rows.push(row),
            None => families.push(Family::of(title, vec![row])),
        }
    }
    families.retain(|family| return !family.rows.is_empty());
    for family in &mut families
    {
        let below = shared_facts(family.rows.iter().flat_map(ListRow::items));
        family.told = family.title.and_then(|title| return beside_heading(title, &below, of_list));
        let place = family.title.and_then(|_| return venues.place_for_all(family.rows.iter().flat_map(keys_of)));
        family.sold = place.and_then(|_| return family.rows.first()).and_then(|row| return keys_of(row).next());
        family.nearest = place.and_then(|place| return venues.nearest(place));
    }
    return families;
}

/// The category and the id of each item that a row stands for.
fn keys_of<'c>(row: &ListRow<'c>) -> impl Iterator<Item = (&'c str, &'c str)> + use<'c>
{
    return row.items().into_iter().map(|item| return (item.category_id.as_str(), item.id.as_str()));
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

/// What the names of the rows below begin with, how many they are, and where to go for them.
/// It is quieter than the heading of a section, for it says where and not when. Returns
/// whether somebody asks for the map.
fn family_head(ui: &mut egui::Ui, (title, count): (&str, usize), told: Option<&str>, way: Option<&str>) -> bool
{
    let mut is_map_asked = false;
    ui.add_space(8.0);
    let color = theme::colors(ui).muted;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let words = ui.label(theme::strong(ui, title, theme::SMALL_SIZE).color(color));
        let count = ui.label(egui::RichText::new(count.to_string()).size(theme::TINY_SIZE).color(theme::colors(ui).faint));
        words.union(count).explained(hints::completion::ALIKE_NAMES.named(title));
        if let Some(way) = way
        {
            let link = ui.link(egui::RichText::new(way).size(theme::SMALL_SIZE));
            is_map_asked = link.explained(&hints::completion::MAP_OF_SHOP).clicked();
        }
        if let Some(told) = told
        {
            let words = egui::RichText::new(told).size(theme::SMALL_SIZE).color(theme::colors(ui).faint);
            ui.add(egui::Label::new(words).truncate()).explained(hints::completion::SHARED.now(told));
        }
    });
    ui.add_space(2.0);
    return is_map_asked;
}

impl<'c> NamedList<'c>
{
    /// `of_list` holds for all of it, and is told above.
    pub(super) fn of(ui: &egui::Ui, sections: Vec<(Section, Vec<ListRow<'c>>)>, (of_list, venues): (&Facts, &'c VenueGoods)) -> Self
    {
        let sections: Vec<(Section, Vec<Family<'c>>)> = sections.into_iter().map(|(section, rows)| return (section, families(rows, of_list, venues))).collect();
        let parts = || return sections.iter().flat_map(|(_, families)| return families);
        let rows = || return parts().flat_map(|family| return &family.rows);
        let head = |section: &Section| {
            let words = theme::strong(ui, &section.head.as_ref()?.text, theme::SMALL_SIZE);
            let galley = egui::WidgetText::from(words).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
            return Some(galley.size().x + HEAD_ENDS);
        };
        let needs = Needs {
            rows: rows().filter_map(|row| return row.widths(ui)).collect(),
            lengths: parts().map(|family| return family.rows.len()).collect(),
            spots: rows().filter(|row| return matches!(row, ListRow::Bunch(_))).map(|row| return row.width_of_name(ui)).fold(0.0, f32::max),
            heads: sections.iter().filter_map(|(section, _)| return head(section)).fold(0.0, f32::max),
        };
        return Self { sections, needs };
    }

    /// The room that the list cannot do without: for the names, and the numbers behind them.
    pub(super) fn least_width(&self, ui: &egui::Ui) -> f32
    {
        let rows = self.sections.iter().flat_map(|(_, families)| return families).flat_map(|family| return &family.rows);
        return rows.map(|row| return row.width_of_name(ui)).fold(0.0, f32::max);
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
        for (section, families) in self.sections
        {
            if let Some(head) = &section.head
            {
                section_head(ui, head, section.items.len());
            }
            if families.iter().all(|family| return family.rows.is_empty())
            {
                ui.weak("Not drawn here. A search or a filter brings them up, and the export has them all.").explained(&hints::completion::NOT_DRAWN);
            }
            for Family { title, told, sold, nearest, mut rows } in families
            {
                if let Some(title) = title
                {
                    let way = sold.map(|_| return nearest.map_or_else(|| return hints::completion::MAP_OF_SHOP.name.to_string(), |place| return format!("Nearest in {place}")));
                    if family_head(ui, (title, rows.len()), told.as_deref(), way.as_deref())
                    {
                        action = sold.map(|(category, item)| return ChecklistAction::ShowOnMap { category: category.to_string(), item: item.to_string() });
                    }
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
        }
        return (action, in_sight);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::bunch::tests::{cells, item};
    use super::super::item_cell::ItemCell;
    use super::super::item_table::COLUMN_GAP;
    use super::super::super::super::window::shops;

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
    fn names_that_begin_alike_stand_under_a_heading_where_the_list_is_long_enough()
    {
        // The beginnings of the names, each with how many follow each other.
        let told = |shops: &[(&str, usize)]| {
            let names = shops.iter().flat_map(|(shop, count)| return (0..*count).map(move |number| return format!("{shop}Shirt {number}")));
            let items: Vec<_> = names.map(|name| return item("clothes", &name, None)).collect();
            let rows = cells(&items).into_iter().map(|cell| return ListRow::Item(ItemCell { shares_its_beginning: cell.item.name.contains(": "), ..cell }));
            let shops = VenueGoods::default();
            let families = families(rows.collect(), &Facts::default(), &shops).into_iter().map(|family| return (family.title.map(str::to_string), family.rows.len()));
            return families.collect::<Vec<_>>();
        };
        let named = |title: &str, count: usize| return (Some(title.to_string()), count);
        assert_eq!(told(&[("Binco: ", 12), ("Zip: ", 9)]), [named("Binco", 12), named("Zip", 9)]);
        assert_eq!(told(&[("Binco: ", 6), ("Zip: ", 5)]), [(None, 11)], "a short list is read as it is");
        assert_eq!(told(&[("Binco: ", 30)]), [(None, 30)], "one heading parts nothing");
        assert_eq!(told(&[("Roman: ", 1), ("Vlad: ", 1)].repeat(12)), [(None, 24)], "the missions of two people keep the order of the story");
        let parts = [("Blade: ", 8), ("", 2), ("Savanna: ", 8), ("Blade: ", 4)];
        assert_eq!(told(&parts), [(None, 2), named("Blade", 12), named("Savanna", 8)], "what belongs to none of them stands above them");
        assert_eq!(told(&[("", 20), ("Blade: ", 6), ("Savanna: ", 6)]), [(None, 32)], "most of them have no beginning to share");
    }

    #[test]
    fn what_has_no_beginning_stands_under_the_shop_that_sells_it()
    {
        let items: Vec<_> = (0..24).map(|number| return item("clothes", &format!("Cap {number}"), None)).collect();
        let ids: Vec<&str> = items.iter().map(|item| return item.id.as_str()).collect();
        let (first, rest) = ids.split_at(10);
        let shops = shops(&[("Hats", first), ("Caps", rest)]);
        let rows = cells(&items).into_iter().map(ListRow::Item).collect();
        let families = families(rows, &Facts::default(), &shops);
        let told: Vec<(Option<&str>, usize, bool)> = families.iter().map(|family| return (family.title, family.rows.len(), family.sold.is_some())).collect();
        assert_eq!(told, [(Some("Hats"), 10, true), (Some("Caps"), 14, true)]);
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
