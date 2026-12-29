//! Several things of one kind at the same spot, in a list that goes by the distance: ten cars
//! to bring to one garage. They are one row, which says how many and which, and opens.

use eframe::egui::{self, vec2};
use std::collections::BTreeSet;
use super::ChecklistAction;
use super::item_cell::{BOX_ROOM, DISTANCE_WIDTH, ITEM_ROW_HEIGHT, ItemCell, PART_GAP, PIECE_GAP, TILE_SIDE, paint_tile_of};
use super::item_table::{ItemTable, RowWidths};
use super::listing::ListedItem;
use super::super::cards::paint_fold_mark;
use super::super::compact_text::{Piece, line_of_pieces};
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, hint_below, title_of_card};
use super::super::hints;
use super::super::map_view::light_row;
use super::super::state_marks::CategoryLook;
use super::super::super::theme::{self, colors};

/// So many rows for one spot are told as one. Two are read as fast as a row for both.
const LEAST: usize = 3;

/// No more of the names are tried for the room behind the kind.
const MOST_NAMED: usize = 8;

/// No more of them are in the hint.
const MOST_IN_HINT: usize = 16;

/// What the fold mark takes, where no list of boxes leaves it the room.
const FOLD_ROOM: f32 = 14.0;

/// A line of an open list.
pub(super) enum ListRow<'a>
{
    Item(ItemCell<'a>),
    Bunch(Bunch<'a>),
}

/// The row of several items at one spot.
pub(super) struct Bunch<'a>
{
    /// The nearest, whose look and place it has.
    first: &'a ListedItem,
    all: Vec<&'a ListedItem>,
    /// What all of them are called together, or else their kind.
    title: &'a str,
    cell: BunchCell<'a>,
    is_open: bool,
}

/// What it has from the cells of its items.
struct BunchCell<'a>
{
    width: f32,
    look: Option<CategoryLook<'a>>,
    distance: String,
    has_sign: bool,
    is_mapped: bool,
    is_lit: bool,
}

/// Whether these are of the same kind, for the same people and at the same spot.
fn are_together(one: &ListedItem, other: &ListedItem) -> bool
{
    let spot = |item: &ListedItem| return item.distance().map(f64::to_bits);
    let is_same_spot = spot(one).is_some() && spot(one) == spot(other);
    return is_same_spot && one.category_id == other.category_id && one.person == other.person && one.characters == other.characters;
}

/// What all of these names begin with, up to a colon: `Truckyard Chop Shop` of
/// `Truckyard Chop Shop: Voxel`.
fn shared_title<'n>(names: &[&'n str]) -> Option<&'n str>
{
    let (title, _) = names.first()?.split_once(": ")?;
    let has_it = |name: &&str| return name.strip_prefix(title).is_some_and(|rest| return rest.starts_with(": "));
    return names.iter().all(has_it).then_some(title);
}

/// The name of an item below this title, without what the title says already.
pub(super) fn name_below<'n>(name: &'n str, title: &str) -> &'n str
{
    return name.strip_prefix(title).and_then(|rest| return rest.strip_prefix(": ")).unwrap_or(name);
}

/// What an open bunch is remembered by, beside the open groups.
fn key_of(first: &ListedItem) -> String
{
    return format!("spot:{}:{}", first.category_id, first.id);
}

/// The rows of a list by distance, where what lies at one spot is one row until it is
/// opened. What it holds comes below it then.
pub(super) fn bunched<'a>(cells: Vec<ItemCell<'a>>, opened: &BTreeSet<String>) -> Vec<ListRow<'a>>
{
    let mut spots: Vec<Vec<ItemCell<'a>>> = Vec::new();
    for cell in cells
    {
        match spots.last_mut().filter(|spot| return spot.last().is_some_and(|last| return are_together(last.item, cell.item)))
        {
            Some(spot) => spot.push(cell),
            None => spots.push(vec![cell]),
        }
    }
    let mut rows = Vec::new();
    for mut spot in spots
    {
        if spot.len() >= LEAST
            && let Some(first) = spot.first()
        {
            let all: Vec<&'a ListedItem> = spot.iter().map(|cell| return cell.item).collect();
            let names: Vec<&'a str> = all.iter().map(|item| return item.name.as_str()).collect();
            let title = shared_title(&names).unwrap_or(&first.item.category);
            let bunch = Bunch {
                first: first.item,
                all,
                title,
                cell: BunchCell {
                    width: first.width,
                    look: first.look,
                    distance: first.distance.clone().unwrap_or_default(),
                    has_sign: first.has_sign(),
                    is_mapped: first.is_mapped,
                    is_lit: spot.iter().any(|cell| return cell.is_lit),
                },
                is_open: opened.contains(&key_of(first.item)),
            };
            let is_open = bunch.is_open;
            rows.push(ListRow::Bunch(bunch));
            if !is_open
            {
                continue;
            }
            // The row above says how far all of them are, and shows what they are.
            for cell in &mut spot
            {
                (cell.distance, cell.look, cell.below) = (Some(String::new()), None, Some(title));
            }
        }
        rows.extend(spot.into_iter().map(ListRow::Item));
    }
    return rows;
}

impl<'a> ListRow<'a>
{
    pub(super) fn set_width(&mut self, width: f32)
    {
        match self
        {
            Self::Item(cell) => cell.width = width,
            Self::Bunch(bunch) => bunch.cell.width = width,
        }
    }

    /// How much room the parts of an item take. The row of a spot has a line of its own.
    pub(super) fn widths(&self, ui: &egui::Ui) -> Option<RowWidths>
    {
        return match self
        {
            Self::Item(cell) => Some(cell.widths(ui)),
            Self::Bunch(_) => None,
        };
    }

    /// What it takes with nothing but its name.
    pub(super) fn width_of_name(&self, ui: &egui::Ui) -> f32
    {
        return match self
        {
            Self::Item(cell) => cell.width_of_name(ui),
            Self::Bunch(bunch) => bunch.width_with(ui, bunch.pieces(ui).get(..2).unwrap_or_default()),
        };
    }

    pub(super) fn show(&self, ui: &mut egui::Ui, table: &ItemTable) -> Option<ChecklistAction>
    {
        return match self
        {
            Self::Item(cell) => cell.show(ui, table),
            Self::Bunch(bunch) => bunch.show(ui),
        };
    }

    /// What its name begins with, up to a colon, where others begin with it as well.
    pub(super) fn beginning(&self) -> Option<&'a str>
    {
        return match self
        {
            Self::Item(cell) if cell.shares_its_beginning => cell.item.name.split_once(": ").map(|(beginning, _)| return beginning),
            Self::Item(_) | Self::Bunch(_) => None,
        };
    }

    /// The same row below a heading that says how its name begins.
    pub(super) fn titled(self, title: &'a str) -> Self
    {
        return match self
        {
            Self::Item(cell) => Self::Item(ItemCell { titled_by: Some(title), shares_its_beginning: false, ..cell }),
            Self::Bunch(bunch) => Self::Bunch(bunch),
        };
    }

    /// The items that it stands for.
    pub(super) fn items(&self) -> Vec<&'a ListedItem>
    {
        return match self
        {
            Self::Item(cell) => vec![cell.item],
            Self::Bunch(bunch) => bunch.all.clone(),
        };
    }
}

impl Bunch<'_>
{
    fn show(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        let (first, cell) = (self.first, &self.cell);
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(cell.width, ITEM_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(cell.width);
            let row = egui::Rect::from_min_size(ui.max_rect().min, vec2(cell.width, ITEM_ROW_HEIGHT));
            let id = ui.id().with(("spot", &first.category_id, &first.id));
            let response = ui.interact(row, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let spoken = format!("{}, {} at one place", self.title, self.all.len());
            response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, self.is_open, &spoken));
            let is_pointed = response.hovered() || response.has_focus();
            if cell.is_lit
            {
                light_row(ui, row.expand2(vec2(4.0, 0.0)));
            }
            if is_pointed
            {
                ui.painter().rect_filled(row.expand2(vec2(4.0, 0.0)), egui::CornerRadius::same(5), colors(ui).hovered);
                action = cell.is_mapped.then(|| return ChecklistAction::Point(first.key()));
            }
            let openness = ui.ctx().animate_bool(id.with("open"), self.is_open);
            let ink = if is_pointed { colors(ui).text } else { colors(ui).muted };
            if cell.has_sign
            {
                let (room, _) = ui.allocate_exact_size(egui::Vec2::splat(BOX_ROOM), egui::Sense::hover());
                paint_fold_mark(ui.painter(), room.center(), openness, ink);
            }
            else
            {
                paint_fold_mark(ui.painter(), egui::pos2(row.right() - FOLD_ROOM / 2.0, row.center().y), openness, ink);
            }
            ui.allocate_ui_with_layout(vec2(DISTANCE_WIDTH, ITEM_ROW_HEIGHT), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_width(DISTANCE_WIDTH);
                ui.label(theme::muted(ui, cell.distance.as_str()));
            });
            if let Some(look) = cell.look
            {
                let (area, _) = ui.allocate_exact_size(egui::Vec2::splat(TILE_SIDE), egui::Sense::hover());
                paint_tile_of(ui, area, look, first);
            }
            let room = ui.available_width() - if cell.has_sign { 0.0 } else { FOLD_ROOM };
            let line = ui.fonts(|fonts| return line_of_pieces(fonts, room - 1.0, PIECE_GAP, &self.pieces(ui)));
            ui.add(egui::Label::new(line).truncate().selectable(false));
            if response.clicked()
            {
                action = Some(ChecklistAction::Toggle(key_of(first)));
            }
            response.explained_by(|ui| self.about(ui));
        });
        return action;
    }

    /// The card of the row: which things are at the place, and what a click does.
    fn about(&self, ui: &mut egui::Ui)
    {
        let ink = colors(ui).text;
        title_of_card(ui, self.title);
        row(ui, "Here", |ui| value(ui, &format!("{} at one place", self.all.len()), ink));
        if let Some(distance) = Some(self.cell.distance.as_str()).filter(|distance| return !distance.is_empty())
        {
            row(ui, "Distance", |ui| value(ui, &format!("{distance} away"), ink));
        }
        if let Some(person) = &self.first.person
        {
            row(ui, "Given by", |ui| value(ui, person, ink));
        }
        row(ui, "Which", |ui| value(ui, &self.names(MOST_IN_HINT, "\n"), ink));
        hint_below(ui, &hints::completion::SPOT);
    }

    fn width_with(&self, ui: &egui::Ui, pieces: &[Piece]) -> f32
    {
        let sign = if self.cell.has_sign { BOX_ROOM + PART_GAP } else { FOLD_ROOM };
        let tile = self.cell.look.map_or(0.0, |_| return TILE_SIDE + PART_GAP);
        let line = ui.fonts(|fonts| return fonts.layout_job(line_of_pieces(fonts, f32::INFINITY, PIECE_GAP, pieces)).size().x);
        return sign + DISTANCE_WIDTH + PART_GAP + tile + line.ceil() + 2.0;
    }

    /// The kind and how many, who gives them, and as many of the names as there is room for.
    fn pieces(&self, ui: &egui::Ui) -> Vec<Piece>
    {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let quiet = egui::FontId::proportional(theme::SMALL_SIZE);
        let colors = colors(ui);
        let mut pieces = vec![
            Piece::new(self.title, &font, colors.text),
            Piece::new(self.all.len().to_string(), &theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.accent),
        ];
        pieces.extend(self.first.person.as_ref().map(|person| return Piece::new(person, &quiet, colors.muted)));
        if !self.is_open
        {
            let named: Vec<String> = (1..=self.all.len().min(MOST_NAMED)).rev().map(|count| return self.names(count, ", ")).collect();
            let mut wordings = named.into_iter();
            if let Some(longest) = wordings.next()
            {
                pieces.push(wordings.fold(Piece::new(longest, &quiet, colors.faint), Piece::or_shorter));
            }
        }
        return pieces;
    }

    /// So many of the names, without what the title says, and a sign that there are more.
    fn names(&self, count: usize, between: &str) -> String
    {
        let named: Vec<&str> = self.all.iter().take(count).map(|item| return name_below(&item.name, self.title)).collect();
        let rest = if count < self.all.len() { "…" } else { "" };
        return format!("{}{rest}", named.join(between));
    }
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use super::super::item_cell::Marking;
    use crate::capabilities::progress::KnownPlace;
    use crate::capabilities::world_map::MarkerState;

    pub(in super::super) fn item(category: &str, name: &str, distance: Option<f64>) -> ListedItem
    {
        return ListedItem {
            category_id: category.to_string(),
            category: category.to_string(),
            id: name.to_string(),
            name: name.to_string(),
            state: MarkerState::Missing,
            place: Some(KnownPlace { area: None, region: None, beside: None, distance, near: None }),
            is_needed: None,
            worth: None,
            hint: String::new(),
            standing: None,
            person: None,
            characters: Vec::new(),
        };
    }

    pub(in super::super) fn cells(items: &[ListedItem]) -> Vec<ItemCell<'_>>
    {
        let cell = |item| {
            return ItemCell {
                item,
                width: 300.0,
                is_mapped: true,
                can_be_visited: true,
                look: None,
                is_mixed: true,
                marking: Marking::Refused("not here"),
                has_boxes: false,
                is_reason_told: false,
                waits_in_list: false,
                tells_how: false,
                distance: Some("190 m".to_string()),
                is_lit: false,
                below: None,
                search: "",
                titled_by: None,
                shares_its_beginning: false,
            };
        };
        return items.iter().map(cell).collect();
    }

    /// How many items each row stands for.
    fn counts(rows: &[ListRow<'_>]) -> Vec<usize>
    {
        return rows.iter().map(|row| return row.items().len()).collect();
    }

    #[test]
    fn what_lies_at_one_spot_is_one_row_until_it_is_opened()
    {
        let cars = ["Banshee", "Cavalcade", "Feltzer"].map(|name| return item("cars", name, Some(190.0)));
        let pigeons = [item("pigeons", "Pigeon 1", Some(190.0)), item("pigeons", "Pigeon 2", Some(200.0)), item("pigeons", "Pigeon 3", Some(210.0))];
        let items: Vec<ListedItem> = cars.into_iter().chain(pigeons).collect();
        assert_eq!(counts(&bunched(cells(&items), &BTreeSet::new())), [3, 1, 1, 1]);
        let opened = BTreeSet::from(["spot:cars:Banshee".to_string()]);
        let rows = bunched(cells(&items), &opened);
        assert_eq!(counts(&rows), [3, 1, 1, 1, 1, 1, 1], "each of them stands below the row");
        let Some(ListRow::Item(first)) = rows.get(1) else
        {
            panic!("the first car comes after the row of all");
        };
        assert_eq!((first.item.name.as_str(), first.distance.as_deref(), first.below), ("Banshee", Some(""), Some("cars")));
        assert_eq!([name_below("Docks: Voxel", "Docks"), name_below("Docks", "Docks"), name_below("Voxel", "Docks")], ["Voxel", "Docks", "Voxel"]);
    }

    #[test]
    fn two_things_and_what_has_no_known_distance_stay_as_they_are()
    {
        let two = [item("cars", "Banshee", Some(190.0)), item("cars", "Cavalcade", Some(190.0))];
        assert_eq!(counts(&bunched(cells(&two), &BTreeSet::new())), [1, 1]);
        let nowhere = ["a", "b", "c"].map(|name| return item("cars", name, None));
        assert_eq!(counts(&bunched(cells(&nowhere), &BTreeSet::new())), [1, 1, 1]);
    }

    #[test]
    fn what_all_the_names_begin_with_is_the_title()
    {
        let shop = ["Truckyard: Voxel", "Truckyard: Bezier", "Truckyard: Betsy"].map(|name| return item("cars", name, Some(510.0)));
        let rows = bunched(cells(&shop), &BTreeSet::new());
        let [ListRow::Bunch(bunch)] = rows.as_slice() else
        {
            panic!("they are one row");
        };
        assert_eq!((bunch.title, bunch.names(2, ", ").as_str(), bunch.names(3, "; ").as_str()), ("Truckyard", "Voxel, Bezier…", "Voxel; Bezier; Betsy"));
        assert_eq!(shared_title(&["Truckyard: Voxel", "Docks: Voxel"]), None);
        assert_eq!(shared_title(&["Banshee", "Cavalcade"]), None);
    }

    #[test]
    fn a_click_opens_the_row()
    {
        let cars = ["Banshee", "Cavalcade", "Feltzer"].map(|name| return item("cars", name, Some(190.0)));
        let rows = bunched(cells(&cars), &BTreeSet::new());
        let context = egui::Context::default();
        let at = egui::pos2(120.0, 20.0);
        let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
        let mut clicked = None;
        for events in [vec![], vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)]]
        {
            let input = egui::RawInput { events, ..Default::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    if let Some(Some(ChecklistAction::Toggle(key))) = rows.first().map(|row| return row.show(ui, &ItemTable::of(&[], 300.0)))
                    {
                        clicked = Some(key);
                    }
                });
            });
        }
        assert_eq!(clicked.as_deref(), Some("spot:cars:Banshee"));
    }
}
