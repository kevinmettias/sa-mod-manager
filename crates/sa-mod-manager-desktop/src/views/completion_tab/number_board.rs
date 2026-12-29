//! A list of things that only have a number, as a board: a small numbered tile for each
//! thing, below the name of its district or behind the name of its series. Two hundred of
//! them are seen at once, and one that is ticked off stays where it is.

use std::collections::HashSet;
use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2, pos2, vec2};
use super::ChecklistAction;
use super::group_cards::columns_in;
use super::item_cell::ItemCell;
use super::listing::{ItemGroup, ListedItem};
use super::numbered::{Block, Count, Line, Numbered, blocks_of, is_numbered, on_the_board, shared_wait};
use super::sections::{When, when_of};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::mod_tile::cut;
use super::super::progress_marks::{progress_bar, share_of};
use super::super::state_marks::availability_color;
use super::super::super::theme::{self, colors};

const TILE: Vec2 = vec2(34.0, 25.0);
const TILE_GAP: f32 = 4.0;
const LINE_HEIGHT: f32 = 31.0;

/// The room of the names: as much as the longest one takes, up to this.
const WIDEST_NAME: f32 = 190.0;
const NAME_GAP: f32 = 12.0;
/// The room for how far a district is, in a list that begins with the nearest.
const DISTANCE_WIDTH: f32 = 54.0;

/// The icon of a series before its name.
const ICON_SIDE: f32 = 20.0;
const ICON_ROOM: f32 = ICON_SIDE + 9.0;

/// Between two lines beside each other, and the fewest tiles that one of them has room for.
const COLUMN_GAP: f32 = 26.0;
const LEAST_ACROSS: usize = 3;

/// A district has its name above its numbers, so that several stand beside each other: how
/// high the name, each row of numbers and the gap below them are, in points.
const DISTRICT_NAME: usize = 19;
const DISTRICT_ROW: usize = 29;
const DISTRICT_END: usize = 9;
const DISTRICT_GAP: f32 = 18.0;
/// Most names have room above their numbers in this width.
const LEAST_DISTRICT: f32 = 138.0;

const HEAD_HEIGHT: f32 = 34.0;
const HEAD_NAME: f32 = 130.0;
const HEAD_BAR: f32 = 90.0;
/// From this width on, the line over a city has room for the bar.
const HEAD_WITH_BAR: f32 = 400.0;

/// Less room than this behind the last tile says nothing about what a line waits for.
const LEAST_REASON: f32 = 110.0;

/// The small tile of the line that says what the looks stand for.
const SAMPLE: Vec2 = vec2(17.0, 13.0);

pub(super) struct NumberBoard
{
    blocks: Vec<Block>,
    /// The same with the lines on which the filter leaves nothing: they are in the figures
    /// over a city, and not on the board.
    whole: Vec<Block>,
    is_nearest_first: bool,
    /// What the filter hides is here too, so that it can be said how much is done.
    is_whole: bool,
}

/// How the lines stand: in so many columns of this width, each with so many tiles across.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape
{
    columns: usize,
    width: f32,
    across: usize,
}

impl Shape
{
    /// So many columns with this gap between them, and this room before the tiles of each.
    fn of(room: f32, columns: usize, (gap, before): (f32, f32)) -> Self
    {
        // cast: allow the columns are a handful
        let count = columns as f32;
        let width = ((room - gap * (count - 1.0)) / count).max(0.0);
        return Self { columns, width, across: across(width - before) };
    }
}

impl NumberBoard
{
    /// Nothing for a list whose things have names.
    pub(super) fn of(group: &ItemGroup, is_nearest_first: bool) -> Option<Self>
    {
        if !is_numbered(group)
        {
            return None;
        }
        let items: Vec<&ListedItem> = on_the_board(group).collect();
        let whole = blocks_of(&items, is_nearest_first);
        let is_meant = |line: &Line| return line.items.iter().any(|index| return *index < group.items.len());
        let whole: Vec<Block> = whole.into_iter().filter(|block| return block.lines.iter().any(is_meant)).collect();
        let mut blocks = whole.clone();
        blocks.iter_mut().for_each(|block| return block.lines.retain(is_meant));
        return Some(Self { blocks, whole, is_nearest_first, is_whole: group.beside.is_some() });
    }

    /// Whether each line has an icon: a series has its own, and districts have none.
    fn has_icons(&self, cells: &[ItemCell<'_>]) -> bool
    {
        return self.blocks.iter().all(|block| return block.region.is_none() && block.lines.len() > 1) && cells.iter().any(|cell| return cell.look.is_some());
    }

    /// The blocks whose lines have their name before the tiles, and not above them.
    fn of_series(&self) -> impl Iterator<Item = &Block>
    {
        return self.blocks.iter().filter(|block| return block.region.is_none());
    }

    fn of_districts(&self) -> impl Iterator<Item = &Block>
    {
        return self.blocks.iter().filter(|block| return block.region.is_some());
    }

    /// The room before the tiles.
    fn before_the_tiles(&self, ui: &egui::Ui, cells: &[ItemCell<'_>]) -> f32
    {
        let font = egui::FontId::proportional(theme::BODY_SIZE);
        let lines = self.of_series().flat_map(|block| return &block.lines);
        let widest = ui.fonts(|fonts| {
            let wide = |line: &Line| return fonts.layout_no_wrap(line.name.clone(), font.clone(), Color32::PLACEHOLDER).size().x;
            return lines.map(wide).fold(0.0, f32::max);
        });
        let distance = if self.is_nearest_first { DISTANCE_WIDTH } else { 0.0 };
        let icon = if self.has_icons(cells) { ICON_ROOM } else { 0.0 };
        return if widest > 0.0 { icon + widest.ceil().min(WIDEST_NAME) + NAME_GAP + distance } else { distance };
    }

    /// The least room that the board still reads well in.
    pub(super) fn least_width(&self, ui: &egui::Ui, cells: &[ItemCell<'_>]) -> f32
    {
        let districts = if self.of_districts().next().is_some() { LEAST_DISTRICT * 2.0 + DISTRICT_GAP } else { 0.0 };
        return (self.before_the_tiles(ui, cells) + room_of(LEAST_ACROSS)).max(districts);
    }

    /// Returns the category and the item of the numbers that are in sight as well.
    pub(super) fn show<'c>(&self, ui: &mut egui::Ui, cells: &[ItemCell<'c>]) -> (Option<ChecklistAction>, HashSet<(&'c str, &'c str)>)
    {
        let mut in_sight = HashSet::new();
        let mut seen = |ui: &egui::Ui, room: Rect, line: &Line| {
            if ui.is_rect_visible(room)
            {
                let items = line.items.iter().filter_map(|index| return cells.get(*index)).map(|cell| return cell.item);
                in_sight.extend(items.map(|item| return (item.category_id.as_str(), item.id.as_str())));
            }
        };
        let mut action = None;
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        legend(ui, cells);
        let before = self.before_the_tiles(ui, cells);
        let shape = self.shape(ui.available_width(), before);
        let district = self.shape_of_districts(ui.available_width());
        for (block, whole) in self.blocks.iter().zip(&self.whole)
        {
            if let Some(region) = &block.region
            {
                self.block_head(ui, region, whole, cells);
                action = self.districts(ui, block, district, (cells, &mut seen)).or(action.take());
                continue;
            }
            let heights: Vec<usize> = block.lines.iter().map(|line| return line.items.len().div_ceil(shape.across)).collect();
            let (places, tallest) = in_columns(&heights, shape.columns);
            // cast: allow the board has some hundred lines at the most
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tallest as f32 * LINE_HEIGHT), Sense::hover());
            for (line, (column, above)) in block.lines.iter().zip(places)
            {
                // cast: allow the board has some hundred lines at the most
                let (column, above) = (column as f32, above as f32);
                let corner = pos2(area.left() + column * (shape.width + COLUMN_GAP), area.top() + above * LINE_HEIGHT);
                let room = Rect::from_min_size(corner, vec2(shape.width, LINE_HEIGHT));
                seen(ui, room, line);
                action = self.line(ui, room, (line, before, shape.across), cells).or(action.take());
            }
        }
        return (action, in_sight);
    }

    /// The columns with which the board is the least high.
    fn shape(&self, room: f32, before: f32) -> Shape
    {
        let (most, _) = columns_in(room, before + room_of(LEAST_ACROSS), COLUMN_GAP);
        let shapes = (1..=most).map(|columns| return Shape::of(room, columns, (COLUMN_GAP, before)));
        let height = |shape: &Shape| {
            let blocks = self.of_series().map(|block| {
                let heights: Vec<usize> = block.lines.iter().map(|line| return line.items.len().div_ceil(shape.across)).collect();
                return in_columns(&heights, shape.columns).1;
            });
            return blocks.sum::<usize>();
        };
        return shapes.min_by_key(height).unwrap_or(Shape::of(room, 1, (COLUMN_GAP, before)));
    }

    /// The same for districts, whose names stand above their tiles: the columns are alike
    /// below every city.
    fn shape_of_districts(&self, room: f32) -> Shape
    {
        let (most, _) = columns_in(room, LEAST_DISTRICT, DISTRICT_GAP);
        let shapes = (1..=most).map(|columns| return Shape::of(room, columns, (DISTRICT_GAP, 0.0)));
        let height = |shape: &Shape| {
            return self.of_districts().map(|block| return in_columns(&heights_of_districts(block, shape.across), shape.columns).1).sum::<usize>();
        };
        return shapes.min_by_key(height).unwrap_or(Shape::of(room, 1, (DISTRICT_GAP, 0.0)));
    }

    /// The districts of a city beside and below each other, each with its numbers.
    fn districts(&self, ui: &mut egui::Ui, block: &Block, shape: Shape, (cells, seen): (&[ItemCell<'_>], &mut impl FnMut(&egui::Ui, Rect, &Line))) -> Option<ChecklistAction>
    {
        let mut action = None;
        let (places, tallest) = in_columns(&heights_of_districts(block, shape.across), shape.columns);
        // cast: allow the board is some thousand points high at the most
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tallest as f32), Sense::hover());
        for (line, (column, above)) in block.lines.iter().zip(places)
        {
            // cast: allow the board is some thousand points high at the most
            let (column, above, name) = (column as f32, above as f32, DISTRICT_NAME as f32);
            let corner = pos2(area.left() + column * (shape.width + DISTRICT_GAP), area.top() + above);
            let here: Vec<&ItemCell<'_>> = line.items.iter().filter_map(|index| return cells.get(*index)).collect();
            seen(ui, Rect::from_min_size(corner, vec2(shape.width, name + TILE.y)), line);
            let named = Rect::from_min_size(corner, vec2(shape.width, name));
            self.name(ui, named, (&line.name, theme::SMALL_SIZE), &here);
            self.explain_name(ui, named, &line.name, &here);
            // cast: allow a name and a row of tiles are some points high
            let tiles = Tiles { corner: pos2(corner.x, corner.y + name), across: shape.across, row: DISTRICT_ROW as f32 };
            action = tiles.show(ui, &here).0.or(action.take());
        }
        return action;
    }

    /// The city, how much of it is done, what can be done there now, and what the rest waits for.
    fn block_head(&self, ui: &mut egui::Ui, region: &str, block: &Block, cells: &[ItemCell<'_>])
    {
        let items = || return block.items().filter_map(|index| return cells.get(index)).map(|cell| return cell.item);
        let count = Count::of(items());
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_HEIGHT), Sense::hover());
        let mut line = ui.new_child(UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut line;
        ui.spacing_mut().item_spacing.x = 10.0;
        let colors = colors(ui);
        let words = |text: egui::RichText| return egui::Label::new(text).selectable(false);
        let mut head = ui.add(words(theme::strong(ui, region, theme::BODY_SIZE)));
        let has_bar = self.is_whole && area.width() >= HEAD_WITH_BAR;
        if has_bar
        {
            ui.add_space((area.left() + HEAD_NAME - ui.cursor().left()).max(0.0));
            head = head.union(progress_bar(ui, HEAD_BAR, share_of(count.done, count.total)));
        }
        let (figures, meant) = if self.is_whole
        {
            (format!("{} of {}", count.done, count.total), format!("{} of {} done", count.done, count.total))
        }
        else
        {
            (count.total.to_string(), format!("{} listed", count.total))
        };
        let figures = ui.add(words(theme::muted(ui, figures)));
        head.union(figures).explained(hints::completion::NUMBERS_OF_REGION.named(region).now(meant));
        if count.now > 0
        {
            let now = format!("{} now", count.now);
            let written = theme::strong(ui, now.as_str(), theme::SMALL_SIZE).color(theme::ink(ui, colors.accent));
            ui.add(words(written)).explained(hints::completion::NUMBERS_NOW.named(now));
        }
        if let Some(wait) = shared_wait(items())
        {
            let shown = ui.add(words(theme::muted(ui, wait.as_str())).truncate());
            shown.explained(hints::completion::NUMBERS_WAIT.now(wait));
        }
    }

    /// One series with its numbers, and what it waits for.
    fn line(&self, ui: &mut egui::Ui, room: Rect, (line, before, across): (&Line, f32, usize), cells: &[ItemCell<'_>]) -> Option<ChecklistAction>
    {
        let here: Vec<&ItemCell<'_>> = line.items.iter().filter_map(|index| return cells.get(*index)).collect();
        let mut named = Rect::from_min_size(room.min, vec2(before, LINE_HEIGHT));
        if self.has_icons(cells)
        {
            let place = Rect::from_center_size(pos2(named.left() + ICON_SIDE / 2.0, named.center().y), Vec2::splat(ICON_SIDE));
            paint_icon(ui, place, &here);
            named.min.x += ICON_ROOM;
        }
        named.max.x -= NAME_GAP;
        self.name(ui, named, (&line.name, theme::BODY_SIZE), &here);
        self.explain_name(ui, Rect::from_min_max(room.min, named.max), &line.name, &here);
        let tiles = Tiles { corner: pos2(room.left() + before, room.top() + (LINE_HEIGHT - TILE.y) / 2.0), across, row: LINE_HEIGHT };
        let (action, end) = tiles.show(ui, &here);
        let behind = room.right() - end.x - NAME_GAP;
        if let Some(wait) = shared_wait(here.iter().map(|cell| return cell.item)).filter(|_| return behind >= LEAST_REASON)
        {
            let shown = cut(ui, &wait, egui::FontId::proportional(theme::SMALL_SIZE), colors(ui).faint, behind);
            let place = Rect::from_min_size(pos2(end.x + NAME_GAP, end.y - shown.size().y / 2.0), shown.size());
            ui.painter().galley(place.min, shown, Color32::PLACEHOLDER);
            if let Some(first) = here.first()
            {
                let id = ui.id().with(("number_wait", &first.item.category_id, &first.item.id));
                ui.interact(place, id, Sense::hover()).explained(hints::completion::NUMBERS_WAIT.now(wait));
            }
        }
        return action;
    }

    /// What the pointer on the name of a line tells: the whole of it, how its numbers stand,
    /// and how far the nearest of them is.
    fn explain_name(&self, ui: &egui::Ui, area: Rect, name: &str, here: &[&ItemCell<'_>])
    {
        let Some(first) = here.first() else
        {
            return;
        };
        let done = here.iter().filter(|cell| return when(cell) == When::Done).count();
        let count = if self.is_whole { format!("{done} of {} done", here.len()) } else { format!("{} listed", here.len()) };
        let now = match nearest_way(here).filter(|way| return !way.is_empty())
        {
            Some(way) => format!("{count}, the nearest {way} away"),
            None => count,
        };
        let id = ui.id().with(("number_line", &first.item.category_id, &first.item.id));
        ui.interact(area, id, Sense::hover()).explained(hints::completion::NUMBERS_OF_LINE.named(name).now(now));
    }

    fn name(&self, ui: &egui::Ui, area: Rect, (name, size): (&str, f32), here: &[&ItemCell<'_>])
    {
        let colors = colors(ui);
        let is_left = here.iter().any(|cell| return when(cell) != When::Done);
        let color = if is_left { colors.text } else { colors.muted };
        let mut room = area.width();
        if self.is_nearest_first
        {
            room -= DISTANCE_WIDTH;
            let place = area.right_center();
            ui.painter().text(place, egui::Align2::RIGHT_CENTER, nearest_way(here).unwrap_or_default(), egui::FontId::proportional(theme::SMALL_SIZE), colors.muted);
        }
        let words = cut(ui, name, egui::FontId::proportional(size), color, room);
        ui.painter().galley(pos2(area.left(), area.center().y - words.size().y / 2.0), words, Color32::PLACEHOLDER);
    }
}

/// How far the nearest of these is, in a list that says so. It is of all of them, also of one
/// that is done: how far it is does not change with that.
fn nearest_way<'c>(here: &[&'c ItemCell<'_>]) -> Option<&'c str>
{
    let way = |cell: &&&ItemCell<'_>| return cell.item.distance().unwrap_or(f64::INFINITY);
    return here.iter().min_by(|one, other| return way(one).total_cmp(&way(other))).and_then(|cell| return cell.distance.as_deref());
}

/// The numbers of one line, so many across.
struct Tiles
{
    corner: egui::Pos2,
    across: usize,
    /// How far below each other the rows are.
    row: f32,
}

impl Tiles
{
    /// What was clicked, and where the last of them ends.
    fn show(&self, ui: &egui::Ui, here: &[&ItemCell<'_>]) -> (Option<ChecklistAction>, egui::Pos2)
    {
        let mut action = None;
        let mut end = self.corner;
        for (below, row) in here.chunks(self.across.max(1)).enumerate()
        {
            for (column, cell) in row.iter().enumerate()
            {
                // cast: allow a line has some hundred tiles at the most
                let (column, below) = (column as f32, below as f32);
                let corner = pos2(self.corner.x + column * (TILE.x + TILE_GAP), self.corner.y + below * self.row);
                let area = Rect::from_min_size(corner, TILE);
                action = tile(ui, area, cell).or(action.take());
                end = area.right_center();
            }
        }
        return (action, end);
    }
}

/// How high the districts of this block are with so many tiles across, in points.
fn heights_of_districts(block: &Block, across: usize) -> Vec<usize>
{
    let rows = |line: &Line| return line.items.len().div_ceil(across.max(1));
    let height = |line: &Line| return rows(line).saturating_mul(DISTRICT_ROW).saturating_add(DISTRICT_NAME.saturating_add(DISTRICT_END));
    return block.lines.iter().map(height).collect();
}

/// The room of so many tiles beside each other.
fn room_of(tiles: usize) -> f32
{
    // cast: allow the tiles across are some dozens at the most
    return tiles as f32 * (TILE.x + TILE_GAP) - TILE_GAP;
}

/// How many tiles this room has beside each other; one at the least.
fn across(room: f32) -> usize
{
    // cast: allow a page is some thousand points wide, and a negative width gives none
    return (((room + TILE_GAP) / (TILE.x + TILE_GAP)).floor() as usize).max(1);
}

/// The column of each of these lines and how much stands above it there, by how high each
/// is, and how high the tallest column gets. They are read down each column.
fn in_columns(heights: &[usize], columns: usize) -> (Vec<(usize, usize)>, usize)
{
    let all: usize = heights.iter().sum();
    let mut most = all.div_ceil(columns.max(1)).max(heights.iter().copied().max().unwrap_or(0));
    loop
    {
        let mut places = Vec::with_capacity(heights.len());
        let (mut column, mut above) = (0_usize, 0_usize);
        for height in heights
        {
            if above > 0 && above.saturating_add(*height) > most
            {
                (column, above) = (column.saturating_add(1), 0);
            }
            places.push((column, above));
            above = above.saturating_add(*height);
        }
        // High lines may leave gaps that ask for a little more.
        if column < columns.max(1) || most >= all
        {
            return (places, most.min(all));
        }
        most = most.saturating_add(1);
    }
}

/// The icon of a series, as it stands: with something to do, later or done.
fn paint_icon(ui: &egui::Ui, area: Rect, here: &[&ItemCell<'_>])
{
    let Some(look) = here.first().and_then(|cell| return cell.look) else
    {
        return;
    };
    let has = |wanted: &[When]| return here.iter().any(|cell| return wanted.contains(&when(cell)));
    match (has(&[When::Now, When::Unsaid]), has(&[When::Later, When::Missed]))
    {
        (true, _) => look.paint_tile(ui.painter(), area),
        (false, true) => look.paint_later_tile(ui, area),
        (false, false) => look.paint_done_tile(ui, area),
    }
}

fn when(cell: &ItemCell<'_>) -> When
{
    return when_of(cell.shown_state(), cell.item.standing.as_ref());
}

/// The ground, the edge and the letters of a number.
fn look_of(ui: &egui::Ui, when: When) -> (Color32, Stroke, Color32)
{
    let colors = colors(ui);
    return match when
    {
        When::Now => (theme::mixed(colors.surface, colors.accent, 0.24), Stroke::NONE, colors.text),
        When::Unsaid => (colors.raised, Stroke::new(1.0_f32, colors.line), colors.text),
        When::Later => (Color32::TRANSPARENT, Stroke::new(1.0_f32, colors.line), colors.muted),
        When::Missed => (Color32::TRANSPARENT, Stroke::new(1.0_f32, theme::mixed(colors.surface, colors.danger, 0.6)), theme::ink(ui, colors.danger)),
        When::Done => (theme::mixed(colors.surface, colors.done, 0.3), Stroke::NONE, theme::ink(ui, colors.done)),
    };
}

/// One number. A click ticks it off, or shows where it is when it cannot be ticked.
fn tile(ui: &egui::Ui, area: Rect, cell: &ItemCell<'_>) -> Option<ChecklistAction>
{
    let id = ui.id().with(("number", &cell.item.category_id, &cell.item.id));
    let response = ui.interact(area, id, Sense::click());
    let when = when(cell);
    let name = cell.item.name.as_str();
    response.widget_info(|| {
        return if cell.can_be_ticked()
        {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, when == When::Done, name)
        }
        else
        {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, cell.is_mapped, name)
        };
    });
    if ui.is_rect_visible(area)
    {
        paint_number(ui, area, cell, when, response.hovered() || response.has_focus());
    }
    let mut action = None;
    if response.hovered() && cell.is_mapped
    {
        action = Some(ChecklistAction::Point(cell.item.key()));
    }
    if response.clicked()
    {
        action = cell.clicked().or(action.take());
    }
    response.context_menu(|ui| {
        if let Some(chosen) = cell.menu(ui)
        {
            action = Some(chosen);
            ui.close_menu();
        }
    });
    let can_click = cell.can_be_ticked() || cell.is_mapped;
    let response = if can_click { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
    let click = cell.click_in_words().unwrap_or_default();
    response.explained_by(|ui| cell.about(ui, click, &hints::completion::NUMBER));
    return action;
}

fn paint_number(ui: &egui::Ui, area: Rect, cell: &ItemCell<'_>, when: When, is_near: bool)
{
    let colors = colors(ui);
    let (ground, plain, ink) = look_of(ui, when);
    let ends = cell.item.standing.as_ref().filter(|_| return when == When::Now).and_then(|standing| return availability_color(&standing.availability));
    let edge = match ends
    {
        _ if cell.is_asked() || cell.is_lit => Stroke::new(2.0_f32, colors.accent),
        _ if is_near => Stroke::new(1.5_f32, colors.accent),
        Some(color) => Stroke::new(1.5_f32, color),
        None => plain,
    };
    let ground = if is_near || cell.is_lit { theme::mixed(colors.surface, if when == When::Done { colors.done } else { colors.accent }, 0.42) } else { ground };
    ui.painter().rect(area, CornerRadius::same(6), ground, edge, StrokeKind::Inside);
    let number = Numbered::of(&cell.item.name).map(|numbered| return numbered.number.to_string()).unwrap_or_default();
    ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, number, theme::strong_font(ui.style(), theme::SMALL_SIZE), ink);
}

/// What the looks of the numbers stand for, as far as the board has them, and what a click does.
fn legend(ui: &mut egui::Ui, cells: &[ItemCell<'_>])
{
    let kinds: [(When, &str, &Hint); 5] = [
        (When::Now, "can be done now", &hints::completion::LOOK_NOW),
        (When::Unsaid, "to do", &hints::completion::LOOK_TO_DO),
        (When::Later, "opens later", &hints::completion::LOOK_LATER),
        (When::Missed, "missed", &hints::completion::LOOK_MISSED),
        (When::Done, "done", &hints::completion::LOOK_DONE),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        for (kind, words, hint) in kinds.into_iter().filter(|(kind, ..)| return cells.iter().any(|cell| return when(cell) == *kind))
        {
            let (area, sample) = ui.allocate_exact_size(SAMPLE, Sense::hover());
            let (ground, edge, _) = look_of(ui, kind);
            ui.painter().rect(area, CornerRadius::same(4), ground, edge, StrokeKind::Inside);
            let told = ui.label(theme::muted(ui, words));
            let number = cells.iter().filter(|cell| return when(cell) == kind).count();
            sample.union(told).explained(hint.now(format!("{number} on this board")));
            ui.add_space(8.0);
        }
        let can_be_ticked = cells.iter().any(ItemCell::can_be_ticked);
        let words = if can_be_ticked { "Click to tick off, right-click for more" } else { "Click to see where it is" };
        let click = egui::RichText::new(words).size(theme::SMALL_SIZE).color(colors(ui).faint);
        // It goes to the next line as a whole.
        ui.add(egui::Label::new(click).extend()).explained(hints::completion::NUMBER_CLICK.named(words));
    });
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::card_sections::tests::{group, item};
    use super::super::item_cell::Marking;
    use crate::capabilities::progress::{Availability, KnownPlace};
    use crate::capabilities::world_map::MarkerState;

    fn tags() -> ItemGroup
    {
        let named = |number: usize| {
            let mut tag = item(None, Availability::Now { ends: None });
            (tag.id, tag.name) = (format!("tag_{number}"), format!("Tag {number}"));
            return tag;
        };
        let done = ListedItem { state: MarkerState::Done, standing: None, ..named(2) };
        return ItemGroup { items: [1, 3, 4, 5, 6].map(named).into(), beside: Some(vec![done]), ..group("Tags", (1, 6), false, 5) };
    }

    /// What a click asks for on the tile that stands as many tiles from the left.
    fn clicked(marking: Marking<'_>, tile: usize) -> Option<ChecklistAction>
    {
        let group = tags();
        let board = NumberBoard::of(&group, false)?;
        let cells: Vec<ItemCell<'_>> = on_the_board(&group)
            .map(|item| {
                return ItemCell { item, width: 0.0, is_mapped: true, can_be_visited: true, look: None, is_mixed: false, marking, has_boxes: true, is_reason_told: false, waits_in_list: false, tells_how: false, distance: None, is_lit: false, below: None, search: "", titled_by: None, shares_its_beginning: false };
            })
            .collect();
        let context = egui::Context::default();
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        let mut first = pos2(0.0, 0.0);
        let mut asked = None;
        for frame in 0..4
        {
            // cast: allow a test clicks on one of six tiles
            let at = pos2(first.x + room_of(tile) + TILE_GAP + TILE.x / 2.0, first.y);
            let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            let events = match frame
            {
                1 => vec![egui::Event::PointerMoved(at)],
                2 => vec![button(true)],
                3 => vec![button(false)],
                _ => Vec::new(),
            };
            let input = egui::RawInput { screen_rect: Some(screen), events, ..egui::RawInput::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                    let drawn = ui.scope(|ui| return board.show(ui, &cells));
                    asked = drawn.inner.0;
                    // cast: allow the row and the gap below it are some points high
                    first = pos2(0.0, drawn.response.rect.bottom() - DISTRICT_ROW as f32 - DISTRICT_END as f32 + TILE.y / 2.0);
                });
            });
        }
        return asked;
    }

    #[test]
    fn a_click_on_a_number_ticks_it_off_and_one_on_a_green_number_takes_that_back()
    {
        let asked = |tile: usize| {
            return match clicked(Marking::InSave { wanted: None }, tile)
            {
                Some(ChecklistAction::Want { item, done, is_done, .. }) => Some((item, done, is_done)),
                _ => None,
            };
        };
        assert_eq!(asked(0), Some(("tag_1".to_string(), true, false)));
        assert_eq!(asked(1), Some(("tag_2".to_string(), false, true)), "what is done stands between the others");
        assert_eq!(asked(2), Some(("tag_3".to_string(), true, false)));
    }

    #[test]
    fn a_district_where_nothing_is_left_is_counted_and_not_listed()
    {
        let mut group = tags();
        let done = [7, 8].map(|number| {
            let mut tag = item(None, Availability::Now { ends: None });
            (tag.id, tag.name) = (format!("tag_{number}"), format!("Tag {number}"));
            (tag.state, tag.standing) = (MarkerState::Done, None);
            tag.place = Some(KnownPlace { area: Some("Done there".to_string()), region: None, beside: None, distance: None, near: None });
            return tag;
        });
        group.beside.as_mut().expect("what is done").extend(done);
        let board = NumberBoard::of(&group, false).expect("numbers");
        let count = |blocks: &[Block]| return blocks.iter().flat_map(|block| return block.items()).count();
        assert_eq!((count(&board.blocks), count(&board.whole)), (6, 8), "the one that is done beside the others stays");
    }

    #[test]
    fn a_click_shows_where_it_is_when_it_cannot_be_ticked()
    {
        let asked = clicked(Marking::Refused("the game works it out"), 3);
        assert!(matches!(asked, Some(ChecklistAction::ShowOnMap { item, .. }) if item == "tag_4"));
        let own = clicked(Marking::ByHand(None), 0);
        assert!(matches!(own, Some(ChecklistAction::Mark { item, done: Some(true), .. }) if item == "tag_1"));
    }

    #[test]
    fn lines_are_read_down_each_column()
    {
        assert_eq!(in_columns(&[1, 1, 1, 1, 1], 2), (vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 1)], 3));
        assert_eq!(in_columns(&[1, 1], 4), (vec![(0, 0), (1, 0)], 1));
        assert_eq!(in_columns(&[], 3), (Vec::new(), 0));
    }

    #[test]
    fn a_high_line_leaves_nothing_behind()
    {
        let heights = [2, 3, 2, 3];
        let (places, tallest) = in_columns(&heights, 2);
        assert!(places.iter().all(|(column, _)| return *column < 2), "{places:?}");
        assert!(places.iter().zip(heights).all(|((_, above), height)| return above + height <= tallest), "{places:?} in {tallest}");
    }

    #[test]
    fn a_narrow_place_still_has_a_tile_in_each_line()
    {
        assert_eq!((across(-20.0), across(room_of(5)), across(room_of(5) - 1.0)), (1, 5, 4));
    }
}
