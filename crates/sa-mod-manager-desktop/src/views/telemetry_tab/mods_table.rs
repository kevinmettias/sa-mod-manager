//! What each mod did so far: a table that is put into another order by a click on the
//! head of a column, and that opens a mod by a click on its line.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Vec2, pos2, vec2};
use super::super::fact_table::HINT_WIDTH;
use super::super::hint::{Explained, Hint, hint_below};
use super::super::hints;
use super::super::icons::Icon;
use super::super::local_datetime;
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::moments::ago;
use super::super::page_parts::{LongList, list_lines, thousands, titled_card, told};
use super::super::super::window::{ManagerWindow, ModTelemetry};
use crate::theme::{self, colors};

/// How many mods are shown at the least before somebody asks for all of them.
const FIRST_MODS: usize = 12;
const ROW_HEIGHT: f32 = 36.0;
const HEAD_HEIGHT: f32 = 24.0;

const PICTURE_SIDE: f32 = 26.0;
const NAME_AT: f32 = PICTURE_SIDE + 10.0;
/// The room a name has at the least: a column that would take of it is left out.
const LEAST_NAME: f32 = 170.0;
/// The room between two columns, and for the sign of the order beside a title.
const BETWEEN: f32 = 18.0;
const SIGN_SIDE: f32 = 12.0;
/// `12 minutes ago`, the longest that the last column says.
const SEEN_WIDTH: f32 = 96.0;
/// The mark under the pointer reaches so far beyond the words.
const BEYOND: f32 = 8.0;
/// How much is left of the picture of a mod that is no longer here.
const GONE: f32 = 0.45;

/// A column of figures.
struct Column
{
    /// What it counts. The name is the title of the column.
    about: &'static Hint,
    /// The same in a line about one mod.
    told: &'static str,
    figure: fn(&ModTelemetry) -> usize,
}

/// The columns, the one that tells the most first: a narrow window leaves out the last ones.
const COLUMNS: [Column; 7] = [
    Column { about: &hints::telemetry::COLUMN_RUNS, told: "Runs it took part in", figure: |row| return row.runs },
    Column { about: &hints::telemetry::COLUMN_COPIED, told: "Files copied into the game", figure: |row| return row.copied_files },
    Column { about: &hints::telemetry::COLUMN_OVERWRITTEN, told: "Files of the game it stood in for", figure: |row| return row.overwritten_files },
    Column { about: &hints::telemetry::COLUMN_HELD_BACK, told: "Files held back, as they belong to a loader", figure: |row| return row.blocked_bootstrap },
    Column { about: &hints::telemetry::COLUMN_MISSING, told: "Files that were not there to copy", figure: |row| return row.missing_sources },
    Column { about: &hints::telemetry::COLUMN_IMPORTS, told: "Times it was imported", figure: |row| return row.imports },
    Column { about: &hints::telemetry::COLUMN_INSTALLS, told: "Times it was installed for good", figure: |row| return row.installs },
];

/// What the lines are put in order by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order
{
    #[default]
    Seen,
    Name,
    /// By the column with this title.
    Figure(&'static str),
}

/// The order, and whether it is the other way round: names from the end of the
/// alphabet, figures from the smallest, the mod that was not used for longest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sorted
{
    by: Order,
    is_turned: bool,
}

impl Sorted
{
    /// A click on the head of the column that is in order already turns it round.
    fn after_click(self, by: Order) -> Self
    {
        return Self { by, is_turned: self.by == by && !self.is_turned };
    }

    fn put_in_order(self, rows: &mut [ModTelemetry], name_of: impl Fn(&str) -> String)
    {
        match self.by
        {
            Order::Seen => rows.sort_by_key(|row| return std::cmp::Reverse(row.last_seen_unix)),
            Order::Name => rows.sort_by_cached_key(|row| return name_of(&row.id).to_lowercase()),
            Order::Figure(title) =>
            {
                let figure = COLUMNS.iter().find(|column| return column.about.name == title).map(|column| return column.figure);
                rows.sort_by_key(|row| return std::cmp::Reverse(figure.map_or(0, |figure| return figure(row))));
            }
        }
        if self.is_turned
        {
            rows.reverse();
        }
    }
}

/// Which columns say anything: one of nothing but zeros does not, and neither does it
/// that each mod was imported once.
fn telling_columns(rows: &[ModTelemetry]) -> Vec<&'static Column>
{
    let tells = |column: &&Column| {
        let most = rows.iter().map(column.figure).max().unwrap_or(0);
        return most > usize::from(column.about.name == hints::telemetry::COLUMN_IMPORTS.name);
    };
    return COLUMNS.iter().filter(tells).collect();
}

/// A column with its place on the line, from the left of the table.
struct Placed
{
    column: &'static Column,
    /// Where its figures end.
    right: f32,
    width: f32,
}

/// The columns that have room beside the names, each as wide as its words.
fn placed(ui: &egui::Ui, columns: &[&'static Column], rows: &[ModTelemetry], width: f32) -> Vec<Placed>
{
    let width_of = |text: String, size: f32| {
        return ui.fonts(|fonts| return fonts.layout_no_wrap(text, FontId::proportional(size), Color32::WHITE).size().x);
    };
    let mut spare = width - NAME_AT - LEAST_NAME - SEEN_WIDTH - BETWEEN;
    let mut shown: Vec<(&'static Column, f32)> = Vec::new();
    for column in columns
    {
        let most = rows.iter().map(column.figure).max().unwrap_or(0);
        let needed = (width_of(column.about.name.to_string(), theme::SMALL_SIZE) + SIGN_SIDE + 2.0).max(width_of(thousands(most), theme::BODY_SIZE));
        spare -= needed + BETWEEN;
        if spare < 0.0
        {
            break;
        }
        shown.push((*column, needed));
    }
    let mut right = width - SEEN_WIDTH - BETWEEN;
    let mut places = Vec::new();
    for (column, width) in shown.into_iter().rev()
    {
        places.push(Placed { column, right, width });
        right -= width + BETWEEN;
    }
    places.reverse();
    return places;
}

/// The head of a column. The one the lines are in order by has a sign beside it.
fn head(ui: &mut egui::Ui, area: Rect, about: &Hint, is_at_the_left: bool, sorted: Option<bool>) -> Response
{
    let title = about.name;
    let response = ui.interact(area, ui.id().with(("mods_table_head", title)), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Button, true, sorted.is_some(), format!("Sort by {title}")));
    let colors = colors(ui);
    let ink = if sorted.is_some() || response.hovered() || response.has_focus() { colors.text } else { colors.muted };
    let (anchor, side) = if is_at_the_left { (area.left(), Align2::LEFT_CENTER) } else { (area.right(), Align2::RIGHT_CENTER) };
    let words = ui.painter().text(pos2(anchor, area.center().y), side, title, FontId::proportional(theme::SMALL_SIZE), ink);
    if let Some(is_turned) = sorted
    {
        let icon = if is_turned { Icon::ChevronUp } else { Icon::ChevronDown };
        let beside = if is_at_the_left { words.right() + SIGN_SIDE / 2.0 + 2.0 } else { words.left() - SIGN_SIDE / 2.0 - 2.0 };
        icon.paint(ui.painter(), pos2(beside, area.center().y), SIGN_SIDE, ink);
    }
    let order = match sorted
    {
        None => "",
        Some(false) => "The table is in this order",
        Some(true) => "The table is in this order, turned round",
    };
    return response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(about.now(order));
}

/// The line with the titles. Returns the order that was asked for.
fn heads(ui: &mut egui::Ui, places: &[Placed], sorted: Sorted) -> Option<Sorted>
{
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_HEIGHT), Sense::hover());
    let state = |by: Order| return (sorted.by == by).then_some(sorted.is_turned);
    let part = |from: f32, to: f32| return Rect::from_x_y_ranges((area.left() + from)..=(area.left() + to), area.y_range());
    let names_end = places.first().map_or(area.width() - SEEN_WIDTH - BETWEEN, |first| return first.right - first.width - BETWEEN);
    let mut asked = None;
    if head(ui, part(0.0, names_end), &hints::telemetry::COLUMN_MOD, true, state(Order::Name)).clicked()
    {
        asked = Some(Order::Name);
    }
    for place in places
    {
        let by = Order::Figure(place.column.about.name);
        if head(ui, part(place.right - place.width, place.right), place.column.about, false, state(by)).clicked()
        {
            asked = Some(by);
        }
    }
    if head(ui, part(area.width() - SEEN_WIDTH, area.width()), &hints::telemetry::COLUMN_SEEN, false, state(Order::Seen)).clicked()
    {
        asked = Some(Order::Seen);
    }
    ui.painter().hline(area.x_range(), area.bottom(), egui::Stroke::new(1.0_f32, colors(ui).line));
    return asked.map(|by| return sorted.after_click(by));
}

/// A mod as its line shows it.
struct Shown<'a>
{
    row: &'a ModTelemetry,
    name: String,
    picture: Option<egui::TextureId>,
    /// It is still in the library, so there is something to open.
    is_here: bool,
}

impl Shown<'_>
{
    fn line(&self, ui: &mut egui::Ui, places: &[Placed]) -> Response
    {
        let sense = if self.is_here { Sense::click() } else { Sense::hover() };
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), sense);
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, self.is_here, &self.name));
        let colors = colors(ui);
        if self.is_here && (response.hovered() || response.has_focus())
        {
            ui.painter().rect_filled(area.expand2(vec2(BEYOND, 0.0)), CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.hovered, 0.6));
        }
        let middle = area.center().y;
        let tile = Rect::from_center_size(pos2(area.left() + PICTURE_SIDE / 2.0, middle), Vec2::splat(PICTURE_SIDE));
        paint_mod_tile(ui, tile, [&self.row.id, &self.name], self.picture, if self.is_here { 1.0 } else { GONE });
        let names_end = places.first().map_or(area.width() - SEEN_WIDTH - BETWEEN, |first| return first.right - first.width - BETWEEN);
        let ink = if self.is_here { colors.text } else { colors.muted };
        let name = cut(ui, &self.name, FontId::proportional(theme::BODY_SIZE), ink, names_end - NAME_AT);
        ui.painter().galley(pos2(area.left() + NAME_AT, middle - name.size().y / 2.0), name, ink);
        for place in places
        {
            let count = (place.column.figure)(self.row);
            // A nothing is quiet, so the figures stand out.
            let (told, ink) = if count == 0 { ("\u{2013}".to_string(), colors.faint) } else { (thousands(count), colors.text) };
            ui.painter().text(pos2(area.left() + place.right, middle), Align2::RIGHT_CENTER, told, FontId::proportional(theme::BODY_SIZE), ink);
        }
        ui.painter().text(pos2(area.right(), middle), Align2::RIGHT_CENTER, ago(self.row.last_seen_unix), FontId::proportional(theme::SMALL_SIZE), colors.muted);
        return if self.is_here { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
    }

    /// Everything that is known of it, also what a narrow window has no column for.
    fn hint(&self, ui: &mut egui::Ui)
    {
        ui.set_max_width(HINT_WIDTH);
        ui.label(theme::strong(ui, self.name.as_str(), theme::BODY_SIZE));
        if self.name != self.row.id
        {
            ui.label(theme::muted(ui, self.row.id.as_str()));
        }
        for column in COLUMNS.iter().filter(|column| return (column.figure)(self.row) > 0)
        {
            ui.label(format!("{}: {}", column.told, thousands((column.figure)(self.row))));
        }
        ui.label(theme::muted(ui, format!("Last seen {}", local_datetime(self.row.last_seen_unix))));
        if !self.is_here
        {
            ui.label(theme::muted(ui, "It is no longer in the library"));
        }
        hint_below(ui, &hints::telemetry::MOD_ROW);
    }
}

impl ManagerWindow
{
    pub(super) fn history_of_mods(&mut self, ui: &mut egui::Ui, room: usize)
    {
        let needle = self.telemetry_search.trim().to_lowercase();
        let is_found = |row: &&ModTelemetry| {
            return needle.is_empty() || row.id.to_lowercase().contains(&needle) || self.name_of_mod(&row.id).to_lowercase().contains(&needle);
        };
        let mut rows: Vec<ModTelemetry> = self.telemetry.mod_history.iter().filter(is_found).cloned().collect();
        let kept = egui::Id::new("telemetry_mods_order");
        let sorted: Sorted = ui.data(|data| return data.get_temp(kept)).unwrap_or_default();
        sorted.put_in_order(&mut rows, |id| return self.name_of_mod(id));
        let mut opened = None;
        titled_card(ui, Icon::Content, &hints::telemetry::MODS_TABLE, |ui| {
            if rows.is_empty()
            {
                told(ui, if self.telemetry.mod_history.is_empty() { "No mod took part in a run yet." } else { "No mod matches." });
                return;
            }
            let columns = telling_columns(&self.telemetry.mod_history);
            let places = placed(ui, &columns, &self.telemetry.mod_history, ui.available_width());
            if let Some(asked) = heads(ui, &places, sorted)
            {
                ui.data_mut(|data| data.insert_temp(kept, asked));
            }
            let list = LongList::new(ui, "telemetry_mods", [rows.len(), room.max(FIRST_MODS)]);
            list_lines(ui, |ui| {
                for row in rows.iter().take(list.shown(ui))
                {
                    let shown = self.mod_with_history(ui.ctx(), row);
                    let line = shown.line(ui, &places);
                    if line.clicked()
                    {
                        opened = Some(row.id.clone());
                    }
                    line.explained_by(|ui| shown.hint(ui));
                }
            });
            list.more_button(ui);
        });
        if let Some(id) = opened
        {
            self.open_mod_details(&id);
        }
    }

    fn mod_with_history<'a>(&mut self, context: &egui::Context, row: &'a ModTelemetry) -> Shown<'a>
    {
        let display = self.mod_display(&row.id);
        let picture = display.thumbnail_path.as_deref().and_then(|path| return self.thumbnails.get_or_load(context, path));
        let picture = picture.map(|texture| return texture.id());
        let is_here = self.state.mods.iter().any(|item| return item.config.id == row.id);
        return Shown { row, name: self.name_of_mod(&row.id), picture, is_here };
    }
}

/// How high a line of the table is, with the room to the next one.
pub(super) const LINE_STEP: f32 = ROW_HEIGHT + 2.0;

#[cfg(test)]
mod tests
{
    use super::*;

    fn row(id: &str, runs: usize, last_seen_unix: u64) -> ModTelemetry
    {
        return ModTelemetry { id: id.to_string(), runs, last_seen_unix, imports: 1, ..ModTelemetry::default() };
    }

    fn in_order(sorted: Sorted) -> Vec<String>
    {
        let mut rows = vec![row("b", 3, 20), row("a", 9, 10), row("c", 5, 30)];
        sorted.put_in_order(&mut rows, str::to_string);
        return rows.into_iter().map(|row| return row.id).collect();
    }

    #[test]
    fn a_second_click_on_a_head_turns_the_order_round()
    {
        let first = Sorted::default();
        assert_eq!(in_order(first), ["c", "b", "a"], "the one seen last is first");
        let by_runs = first.after_click(Order::Figure("Runs"));
        assert_eq!(in_order(by_runs), ["a", "c", "b"]);
        assert_eq!(in_order(by_runs.after_click(Order::Figure("Runs"))), ["b", "c", "a"]);
        let by_name = by_runs.after_click(Order::Name);
        assert_eq!(in_order(by_name), ["a", "b", "c"], "another column starts its own way");
    }

    #[test]
    fn a_column_that_says_nothing_is_left_out()
    {
        let titles = |rows: &[ModTelemetry]| return telling_columns(rows).iter().map(|column| return column.about.name).collect::<Vec<_>>();
        assert_eq!(titles(&[row("a", 1, 0), row("b", 0, 0)]), ["Runs"], "each was imported once");
        let twice = ModTelemetry { imports: 2, missing_sources: 4, ..row("a", 1, 0) };
        assert_eq!(titles(&[twice]), ["Runs", "Missing", "Imports"]);
    }

    #[test]
    fn a_narrow_table_keeps_the_names_and_the_first_columns()
    {
        let rows = [ModTelemetry { copied_files: 1_234_567, overwritten_files: 12, ..row("a", 40, 0) }];
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let columns = telling_columns(&rows);
                let titles = |width: f32| return placed(ui, &columns, &rows, width).iter().map(|place| return place.column.about.name).collect::<Vec<_>>();
                assert_eq!(titles(800.0), ["Runs", "Copied", "Overwritten"]);
                assert_eq!(titles(410.0), ["Runs"]);
                assert!(titles(200.0).is_empty());
                let wide = placed(ui, &columns, &rows, 800.0);
                assert!(wide.iter().zip(wide.iter().skip(1)).all(|(one, next)| return one.right <= next.right - next.width), "none lies on another");
                assert!(wide.first().is_some_and(|first| return first.right - first.width >= NAME_AT + LEAST_NAME));
            });
        });
    }
}
