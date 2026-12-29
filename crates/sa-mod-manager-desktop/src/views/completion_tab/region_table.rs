//! What is done in each city and county: a table with a line for each category
//! and a column for each region. A click on a figure lists those items. The names
//! of the regions and of the categories stay in sight while the figures move.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Vec2, pos2, vec2};
use super::group_cards::paint_category;
use super::listing::{NO_PLACE, RegionFigures};
use super::super::cards::{card, heading};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::progress_marks::{paint_bar, progress_bar, share_of, whole_percent};
use super::super::state_marks::CategoryLook;
use super::look_of;
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter};
use super::super::page_parts::thousands;
use crate::capabilities::world_map::regions::Tally;

/// With more regions than this, a table is a wall of figures.
const MOST_COLUMNS: usize = 14;

/// The room of the names: as much as the longest one takes, up to this, and more
/// where the columns leave some.
const WIDEST_NAMES: f32 = 330.0;
const LEAST_COLUMN: f32 = 68.0;
const WIDEST_COLUMN: f32 = 132.0;
const HEAD_HEIGHT: f32 = 70.0;
const ROW_HEIGHT: f32 = 38.0;
const TILE_SIDE: f32 = 22.0;

/// The line that tells where the game's own percentage is still to be had.
const WORTH_NAME: &str = hints::completion::REGION_WORTH.name;
/// Less than this is nothing that one decimal would show.
const LEAST_WORTH: f64 = 0.05;
/// Between a tile and its name, and after the name.
const NAME_GAP: f32 = 9.0;
const NAME_END: f32 = 6.0;
const CELL_BAR: f32 = 3.0;
/// Between a figure and the count of what can be done now, and beside them.
const NOW_GAP: f32 = 8.0;
const CELL_MARGIN: f32 = 5.0;
/// Beside the name of a region, both sides together, and the smallest letters it is written in.
const HEAD_MARGIN: f32 = 6.0;
const LEAST_HEAD_SIZE: f32 = 9.5;

/// What a click in the table asks to be listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WantedList
{
    /// One region, or all of them.
    pub(super) region: Option<String>,
    /// One category, or all of them.
    pub(super) category: Option<String>,
}

/// Whether there are regions to put beside each other.
pub(super) fn fits_a_table(regions: usize) -> bool
{
    return (2..=MOST_COLUMNS).contains(&regions);
}

/// What a click on a figure lists: the filter does not change the table, but it
/// holds for the list that opens.
fn click_in_words(filter: ChecklistFilter) -> &'static str
{
    return match filter
    {
        ChecklistFilter::ToDo => "Click a figure to list what is left there.",
        ChecklistFilter::Now => "Click a figure to list what can be done there now.",
        ChecklistFilter::Ending => "Click a figure to list what ends there.",
        ChecklistFilter::Missed => "Click a figure to list what is missed there.",
        ChecklistFilter::All => "Click a figure to list everything there.",
        ChecklistFilter::Done => "Click a figure to list what is done there.",
    };
}

pub(super) fn region_table(ui: &mut egui::Ui, checklist: &Checklist, figures: &RegionFigures<'_>, filter: ChecklistFilter) -> Option<WantedList>
{
    return card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            heading(ui, Icon::Map, &hints::completion::REGION_TABLE);
            ui.label(theme::muted(ui, click_in_words(filter))).explained(hints::completion::REGION_CLICK.now(click_in_words(filter)));
            if figures.open.count(None, None) > 0
            {
                let blue = ui.label(theme::strong(ui, "Blue", theme::SMALL_SIZE).color(theme::ink(ui, colors(ui).accent)));
                blue.explained(&hints::completion::REGION_BLUE);
                ui.label(theme::muted(ui, "can be done now.")).explained(&hints::completion::REGION_BLUE);
            }
        });
        ui.add_space(6.0);
        let regions = figures.tallies.regions();
        // The first column has everything together.
        let columns: Vec<Option<&str>> = std::iter::once(None).chain(regions.into_iter().map(Some)).collect();
        // cast: allow a table has a handful of columns
        let count = columns.len() as f32;
        let width = ui.available_width();
        let longest = longest_name(ui, listed_categories(checklist, figures).map(|(_, _, name)| return name).chain([WORTH_NAME]));
        let column = ((width - longest) / count).clamp(LEAST_COLUMN, WIDEST_COLUMN);
        let names = (width - column * count).clamp(longest, WIDEST_NAMES);
        let table = Table { figures, columns, column, names };
        let wanted = egui::ScrollArea::horizontal().id_salt("region_table").show(ui, |ui| return table.show(ui, checklist)).inner;
        return wanted;
    });
}

/// The categories with something in a region: which each is, its id and its name.
fn listed_categories<'c>(checklist: &'c Checklist, figures: &'c RegionFigures<'_>) -> impl Iterator<Item = (usize, &'c str, &'c str)>
{
    let all = checklist.report.categories.iter().enumerate();
    let listed = all.filter(|(_, category)| return figures.tallies.category(&category.id).total > 0);
    return listed.map(|(index, category)| return (index, category.id.as_str(), category.name.as_str()));
}

/// The room that the longest of these names takes, with its tile.
fn longest_name<'n>(ui: &egui::Ui, names: impl Iterator<Item = &'n str>) -> f32
{
    let widest = ui.fonts(|fonts| {
        let font = egui::FontId::proportional(theme::BODY_SIZE);
        let wide = |name: &str| return fonts.layout_no_wrap(name.to_string(), font.clone(), egui::Color32::PLACEHOLDER).size().x;
        return names.map(wide).fold(0.0, f32::max);
    });
    return (TILE_SIDE + NAME_GAP + widest.ceil() + NAME_END).min(WIDEST_NAMES);
}

/// What stands over a column: a region, everything together, or what has no known place.
fn name_of_column(region: Option<&str>) -> &str
{
    return match region
    {
        None => "Everything",
        Some(NO_PLACE) => "No place",
        Some(region) => region,
    };
}

struct Table<'t>
{
    figures: &'t RegionFigures<'t>,
    columns: Vec<Option<&'t str>>,
    /// The width of a column, and that of the names before them.
    column: f32,
    names: f32,
}

impl Table<'_>
{
    fn show(&self, ui: &mut egui::Ui, checklist: &Checklist) -> Option<WantedList>
    {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let mut wanted = None;
        let (names, cells) = self.cells(ui, HEAD_HEIGHT);
        if self.figures.worth(None) >= LEAST_WORTH
        {
            wanted = self.worth_line(ui);
        }
        for (index, id, name) in listed_categories(checklist, self.figures)
        {
            let look = look_of(checklist, index, id);
            wanted = self.line(ui, id, name, look).or(wanted);
        }
        // Drawn last, for the lines pass below it. The last one stays in sight with it.
        let lowest = ui.min_rect().bottom() - HEAD_HEIGHT - ROW_HEIGHT;
        let down = held_in_sight(names.top(), ui.clip_rect().top(), lowest) - names.top();
        let moved = |cell: Rect| return cell.translate(vec2(0.0, down));
        let cells: Vec<Rect> = cells.into_iter().map(moved).collect();
        return self.head(ui, moved(names), &cells, down > 0.0).or(wanted);
    }

    /// How far the names of the categories move to the right to stay in sight.
    fn names_aside(&self, ui: &egui::Ui, names: Rect) -> f32
    {
        // cast: allow a table has a handful of columns
        let last = names.left() + self.column * (self.columns.len() as f32 - 1.0);
        return held_in_sight(names.left(), ui.clip_rect().left(), last) - names.left();
    }

    fn tally(&self, region: Option<&str>, category: Option<&str>) -> Tally
    {
        let tallies = &self.figures.tallies;
        return match (region, category)
        {
            (Some(region), Some(category)) => tallies.cell(region, category),
            (Some(region), None) => tallies.region(region),
            (None, Some(category)) => tallies.category(category),
            (None, None) => tallies.all(),
        };
    }

    /// A line of the table: the room of the names, and that of each column.
    fn cells(&self, ui: &mut egui::Ui, height: f32) -> (Rect, Vec<Rect>)
    {
        // cast: allow a table has a handful of columns
        let width = self.names + self.column * self.columns.len() as f32;
        let (line, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let mut left = line.left() + self.names;
        let cells = self.columns.iter().map(|_| {
            let cell = Rect::from_min_size(pos2(left, line.top()), vec2(self.column, height));
            left += self.column;
            return cell;
        });
        let cells = cells.collect();
        return (Rect::from_min_size(line.min, vec2(self.names, height)), cells);
    }

    /// The names of the regions, each with how much of it is done. `is_held` says
    /// that lines of the table are below it.
    fn head(&self, ui: &mut egui::Ui, names: Rect, cells: &[Rect], is_held: bool) -> Option<WantedList>
    {
        let mut wanted = None;
        let colors = colors(ui);
        if is_held
        {
            let whole = cells.iter().fold(names, |whole, cell| return whole.union(*cell));
            cover(ui, whole, "head");
            ui.painter().hline(whole.x_range(), whole.bottom(), (1.0_f32, colors.line));
        }
        for (region, cell) in self.columns.iter().zip(cells.iter().copied())
        {
            let name = name_of_column(*region);
            let tally = self.tally(*region, None);
            let now = self.figures.open.count(*region, None);
            let hint = match region
            {
                None => &hints::completion::REGION_COLUMN_OF_ALL,
                Some(NO_PLACE) => &hints::completion::REGION_PLACELESS,
                Some(_) => &hints::completion::REGION_COLUMN,
            };
            let response = figure_cell(ui, cell, &format!("head {name}"), hint.named(name).now(stands(tally, now)));
            let share = share_of(tally.done, tally.total);
            let ink = if tally.is_complete() { colors.done } else { colors.muted };
            let percent = ui.painter().layout_no_wrap(whole_percent(f64::from(share) * 100.0), egui::FontId::proportional(theme::SMALL_SIZE), ink);
            figure_and_now(ui, cell, cell.bottom() - 20.0, percent, now);
            let painter = ui.painter();
            let font = theme::strong_font(ui.style(), size_in(ui, name, cell.width() - HEAD_MARGIN));
            let mut job = egui::text::LayoutJob::simple(name.to_string(), font, colors.text, cell.width() - HEAD_MARGIN);
            job.halign = egui::Align::Center;
            let name = ui.fonts(|fonts| return fonts.layout_job(job));
            painter.galley(pos2(cell.center().x, cell.top() + 23.0 - name.size().y / 2.0), name, colors.text);
            bar_below(painter, cell, share, [colors.done, colors.line]);
            if response.clicked()
            {
                wanted = Some(WantedList { region: region.map(str::to_string), category: None });
            }
        }
        let aside = self.names_aside(ui, names);
        if aside > 0.0
        {
            let corner = names.translate(vec2(aside, 0.0));
            cover(ui, corner, "corner");
            ui.painter().vline(corner.right(), corner.y_range(), (1.0_f32, colors.line));
        }
        return wanted;
    }

    fn line(&self, ui: &mut egui::Ui, id: &str, name: &str, look: CategoryLook<'_>) -> Option<WantedList>
    {
        let mut wanted = None;
        let (names, cells) = self.cells(ui, ROW_HEIGHT);
        let colors = colors(ui);
        let painter = ui.painter().clone();
        let ends = names.left()..=cells.last().map_or(names.right(), |cell| return cell.right());
        for (region, cell) in self.columns.iter().zip(cells)
        {
            let tally = self.tally(*region, Some(id));
            let place = name_of_column(*region);
            let title = format!("{place}, {name}");
            if tally.total == 0
            {
                painter.text(cell.center(), Align2::CENTER_CENTER, "\u{2013}", egui::FontId::proportional(theme::SMALL_SIZE), colors.faint);
                self.explain_dash(ui, (names, cell), &format!("{id} {place}"), hints::completion::REGION_NOTHING.named(title));
                continue;
            }
            let now = self.figures.open.count(*region, Some(id));
            let response = figure_cell(ui, cell, &format!("{id} {place}"), hints::completion::REGION_CELL.named(title).now(stands(tally, now)));
            paint_figures(ui, cell, tally, now, region.is_none());
            if response.clicked()
            {
                wanted = Some(WantedList { region: region.map(str::to_string), category: Some(id.to_string()) });
            }
        }
        let said = hints::completion::REGION_ROW.named(name).now(stands(self.tally(None, Some(id)), self.figures.open.count(None, Some(id))));
        self.name_of_line(ui, names, id, said, |ui, tile| paint_category(ui, tile, look, self.figures.when(id)));
        painter.hline(ends, names.top(), (1.0_f32, colors.line));
        return wanted;
    }

    /// What is left in each region is worth in the game's own percentage. The region
    /// with the most of it stands out.
    fn worth_line(&self, ui: &mut egui::Ui) -> Option<WantedList>
    {
        let mut wanted = None;
        let (names, cells) = self.cells(ui, ROW_HEIGHT);
        let colors = colors(ui);
        let ends = names.left()..=cells.last().map_or(names.right(), |cell| return cell.right());
        let most = self.columns.iter().flatten().filter(|region| return **region != NO_PLACE).map(|region| return self.figures.worth(Some(region))).fold(0.0, f64::max);
        for (region, cell) in self.columns.iter().zip(cells)
        {
            let worth = self.figures.worth(*region);
            let place = name_of_column(*region);
            if worth < LEAST_WORTH
            {
                ui.painter().text(cell.center(), Align2::CENTER_CENTER, "\u{2013}", egui::FontId::proportional(theme::SMALL_SIZE), colors.faint);
                self.explain_dash(ui, (names, cell), &format!("worth {place}"), hints::completion::REGION_WORTH_NOTHING.named(place));
                continue;
            }
            let said = hints::completion::REGION_WORTH_CELL.named(place).now(format!("What is left there adds {worth:.1}% to the game's own percentage"));
            let response = figure_cell(ui, cell, &format!("worth {place}"), said);
            let is_most = region.is_some_and(|region| return region != NO_PLACE) && worth >= most;
            let font = if is_most || region.is_none() { theme::strong_font(ui.style(), theme::SMALL_SIZE) } else { egui::FontId::proportional(theme::SMALL_SIZE) };
            let ink = if is_most { colors.done } else { colors.text };
            ui.painter().text(cell.center(), Align2::CENTER_CENTER, format!("{worth:.1}%"), font, ink);
            if response.clicked()
            {
                wanted = Some(WantedList { region: region.map(str::to_string), category: None });
            }
        }
        self.name_of_line(ui, names, "worth", (&hints::completion::REGION_WORTH).into(), |ui, tile| {
            Icon::Flag.paint(ui.painter(), tile.center(), TILE_SIDE - 6.0, colors.accent);
        });
        ui.painter().hline(ends, names.top(), (1.0_f32, colors.line));
        return wanted;
    }

    /// Say something about a cell that has nothing to click, as far as neither the names
    /// before its line nor the head of the table lie over it.
    fn explain_dash(&self, ui: &egui::Ui, (names, cell): (Rect, Rect), id: &str, said: Said<'_>)
    {
        let seen = below_the_head(ui, cell);
        let seen = seen.with_min_x(seen.left().max(names.right() + self.names_aside(ui, names)));
        if seen.is_positive()
        {
            ui.interact(seen, ui.id().with(("region_dash", id)), egui::Sense::hover()).explained(said);
        }
    }

    /// The tile and the name before a line, which stay in sight, with what is said about
    /// them. Drawn last, for the figures pass below them.
    fn name_of_line(&self, ui: &egui::Ui, names: Rect, id: &str, said: Said<'_>, paint_tile: impl FnOnce(&egui::Ui, Rect))
    {
        let colors = colors(ui);
        let painter = ui.painter();
        let aside = self.names_aside(ui, names);
        let names = names.translate(vec2(aside, 0.0));
        let response = if aside > 0.0
        {
            let covered = cover(ui, names, id);
            painter.vline(names.right(), names.y_range(), (1.0_f32, colors.line));
            covered
        }
        else
        {
            let seen = below_the_head(ui, names);
            let seen = if seen.is_positive() { seen } else { Rect::from_min_size(names.min, Vec2::ZERO) };
            ui.interact(seen, ui.id().with(("region_name", id)), egui::Sense::hover())
        };
        let tile = Rect::from_center_size(pos2(names.left() + TILE_SIDE / 2.0, names.center().y), Vec2::splat(TILE_SIDE));
        paint_tile(ui, tile);
        let left = tile.right() + NAME_GAP;
        let mut job = egui::text::LayoutJob::simple_singleline(said.name().to_string(), egui::FontId::proportional(theme::BODY_SIZE), colors.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(names.right() - NAME_END - left);
        let text = ui.fonts(|fonts| return fonts.layout_job(job));
        painter.galley(pos2(left, names.center().y - text.size().y / 2.0), text, colors.text);
        response.explained(said);
    }
}

/// The part of a line that the head of the table does not lie over while it stays in sight.
fn below_the_head(ui: &egui::Ui, line: Rect) -> Rect
{
    return line.with_min_y(line.top().max(ui.clip_rect().top() + HEAD_HEIGHT));
}

/// Where something that begins at `start` is drawn so that it stays in sight, when
/// what is seen begins at `seen`. It goes no further than `last`.
fn held_in_sight(start: f32, seen: f32, last: f32) -> f32
{
    return seen.clamp(start, last.max(start));
}

/// Lay the ground of the card over what passes below, which can not be clicked there.
fn cover(ui: &egui::Ui, area: Rect, name: &str) -> egui::Response
{
    ui.painter().rect_filled(area, CornerRadius::ZERO, colors(ui).surface);
    return ui.interact(area, ui.id().with(("region_cover", name)), egui::Sense::click());
}

/// The size in which no word of a name is broken in a column of this width.
fn size_in(ui: &egui::Ui, name: &str, width: f32) -> f32
{
    let font = theme::strong_font(ui.style(), theme::SMALL_SIZE);
    let long = |word: &str| return ui.painter().layout_no_wrap(word.to_string(), font.clone(), Color32::PLACEHOLDER).size().x;
    let longest = name.split(' ').map(long).fold(1.0, f32::max);
    return (theme::SMALL_SIZE * (width / longest).min(1.0)).max(LEAST_HEAD_SIZE);
}

/// Write a figure in the middle of `cell` at `height`, and in blue behind it how
/// much can be done now. Where there is no room for both, a dot stands for it.
fn figure_and_now(ui: &egui::Ui, cell: Rect, height: f32, figure: std::sync::Arc<egui::Galley>, now: usize)
{
    let painter = ui.painter();
    let blue = theme::ink(ui, colors(ui).accent);
    let count = painter.layout_no_wrap(now.to_string(), theme::strong_font(ui.style(), theme::SMALL_SIZE), blue);
    let both = figure.size().x + NOW_GAP + count.size().x;
    let has_room = now > 0 && both <= cell.width() - CELL_MARGIN * 2.0;
    let left = cell.center().x - if has_room { both } else { figure.size().x } / 2.0;
    let right = left + figure.size().x;
    painter.galley(pos2(left, height - figure.size().y / 2.0), figure, blue);
    if has_room
    {
        painter.galley(pos2(right + NOW_GAP, height - count.size().y / 2.0), count, blue);
    }
    else if now > 0
    {
        painter.circle_filled(pos2((right + 5.0).min(cell.right() - 3.0), height - 5.0), 2.5, colors(ui).accent);
    }
}

/// `40 of 100 done, 60 left, 12 can be done now`.
fn stands(tally: Tally, now: usize) -> String
{
    let left = match tally.left()
    {
        0 => "All done".to_string(),
        _ if tally.unsure > 0 => tally.in_words(),
        left => format!("{} of {} done, {left} left", tally.done, tally.total),
    };
    let now = if now > 0 { format!(", {now} can be done now") } else { String::new() };
    return format!("{left}{now}");
}

/// The part of the table that is clicked, lit up under the pointer.
fn figure_cell(ui: &mut egui::Ui, cell: Rect, name: &str, said: Said<'_>) -> egui::Response
{
    let response = ui.interact(cell, ui.id().with(("region_cell", name)), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, said.name()));
    if response.hovered() || response.has_focus()
    {
        ui.painter().rect_filled(cell.shrink(2.0), CornerRadius::same(theme::CONTROL_CORNER), colors(ui).hovered);
    }
    return response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said);
}

fn paint_figures(ui: &egui::Ui, cell: Rect, tally: Tally, now: usize, is_sum: bool)
{
    let colors = colors(ui);
    let painter = ui.painter();
    let middle = pos2(cell.center().x, cell.center().y - 4.0);
    let font = if is_sum { theme::strong_font(ui.style(), theme::SMALL_SIZE) } else { egui::FontId::proportional(theme::SMALL_SIZE) };
    let ink = match tally
    {
        _ if tally.is_complete() => colors.done,
        Tally { done: 0, .. } => colors.muted,
        _ => colors.text,
    };
    let text = painter.layout_no_wrap(tally.figures().replace('/', " / "), font.clone(), ink);
    if tally.is_complete()
    {
        const CHECK_ROOM: f32 = 17.0;
        // All of it is done: in a narrow column one of the two equal figures says so.
        let is_wide = text.size().x + CHECK_ROOM > cell.width() - CELL_MARGIN;
        let text = if is_wide { painter.layout_no_wrap(tally.done.to_string(), font, ink) } else { text };
        let left = middle.x - (text.size().x + CHECK_ROOM) / 2.0;
        Icon::Check.paint(painter, pos2(left + 6.0, middle.y), 13.0, colors.done);
        painter.galley(pos2(left + CHECK_ROOM, middle.y - text.size().y / 2.0), text, ink);
    }
    else
    {
        figure_and_now(ui, cell, middle.y, text, now);
    }
    bar_below(painter, cell, share_of(tally.done, tally.total), [colors.done, colors.line]);
}

fn bar_below(painter: &egui::Painter, cell: Rect, share: f32, ink: [Color32; 2])
{
    let bar = Rect::from_min_max(pos2(cell.left() + 9.0, cell.bottom() - 7.0 - CELL_BAR), pos2(cell.right() - 9.0, cell.bottom() - 7.0));
    paint_bar(painter, bar, share, ink);
}

/// What was clicked over the list of one region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RegionClick
{
    ShowOnMap,
    Leave,
}

/// How much of the region that is listed is done, and the ways out of it.
pub(super) fn region_head(ui: &mut egui::Ui, region: &str, tally: Tally) -> Option<RegionClick>
{
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        heading(ui, Icon::Pin, hints::completion::REGION_ALONE.named(region));
        ui.add_space(4.0);
        progress_bar(ui, 160.0, share_of(tally.done, tally.total)).explained(&hints::completion::REGION_SHARE);
        let ink = if tally.is_complete() { colors(ui).done } else { colors(ui).muted };
        // Of what the save only counts for all regions together there is no share.
        let percent = f64::from(share_of(tally.done, tally.total)) * 100.0;
        let share = if tally.unsure == 0 { format!(", {}", whole_percent(percent)) } else { String::new() };
        ui.label(egui::RichText::new(format!("{}{share}", tally.in_words())).color(ink)).explained(&hints::completion::REGION_SHARE);
        let offer = |ui: &mut egui::Ui, icon: Icon, hint: &'static Hint| return labeled_button(ui, icon, hint.name, Weight::Plain).explained(hint).clicked();
        if offer(ui, Icon::Map, &hints::completion::MAP_OF_REGION)
        {
            clicked = Some(RegionClick::ShowOnMap);
        }
        if offer(ui, Icon::Close, &hints::completion::LEAVE_REGION)
        {
            clicked = Some(RegionClick::Leave);
        }
    });
    return clicked;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_figure_says_what_it_stands_for()
    {
        let some = Tally { done: 40, missing: 60, unsure: 0, total: 100 };
        assert_eq!(stands(some, 0), "40 of 100 done, 60 left");
        assert_eq!(stands(some, 12), "40 of 100 done, 60 left, 12 can be done now");
        assert_eq!(stands(Tally { done: 3, missing: 0, unsure: 0, total: 3 }, 0), "All done");
    }

    #[test]
    fn the_names_stay_in_sight_as_long_as_the_table_is()
    {
        assert!((held_in_sight(100.0, 40.0, 900.0) - 100.0).abs() < 0.01, "nothing is scrolled");
        assert!((held_in_sight(-300.0, 40.0, 900.0) - 40.0).abs() < 0.01, "at the edge of what is seen");
        assert!((held_in_sight(-300.0, 40.0, -20.0) + 20.0).abs() < 0.01, "it leaves with the last line");
        assert!((held_in_sight(100.0, 400.0, 60.0) - 100.0).abs() < 0.01, "a table without lines");
    }

    #[test]
    fn the_table_says_what_a_click_lists_under_each_filter()
    {
        let filters = [ChecklistFilter::ToDo, ChecklistFilter::Now, ChecklistFilter::Ending, ChecklistFilter::Missed, ChecklistFilter::All, ChecklistFilter::Done];
        let told: std::collections::BTreeSet<&str> = filters.into_iter().map(click_in_words).collect();
        assert_eq!(told.len(), filters.len(), "each filter lists something else");
    }

    #[test]
    fn one_region_or_very_many_make_no_table()
    {
        assert_eq!([0, 1, 2, 9, 40].map(fits_a_table), [false, false, true, true, false]);
    }
}
