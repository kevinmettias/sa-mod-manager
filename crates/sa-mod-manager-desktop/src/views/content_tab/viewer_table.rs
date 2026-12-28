//! The table every viewer lists files in: the columns its section asks for,
//! as wide as the page and capped at a row limit.

use super::super::super::theme::{self, colors};
use crate::model::{ViewerColumn, ViewerColumnKind};
use crate::planning::ViewerRow;
use eframe::egui::{self, Color32, Label, Rect, UiBuilder, pos2, vec2};
use std::collections::BTreeMap;

const NOTHING: &str = "—";

/// How many files one table lists.
const ROW_CAP: usize = 3000;

const ROW_HEIGHT: f32 = 26.0;
const ROW_CORNER: f32 = 5.0;
const CELL_GAP: f32 = 12.0;
/// What stays free at both ends of a row.
const ROW_MARGIN: f32 = 8.0;

/// The words of a kind are short and few, so its column does not grow.
const KIND_WIDTH: f32 = 88.0;

/// The path takes so many times the room of a column with names.
const PATH_SHARE: f32 = 1.6;

/// How the tables of the page show what is not in the files themselves.
#[derive(Clone, Copy)]
pub(in crate::views) struct TableLook<'a>
{
    /// Of a mod that wins a file others bring too.
    pub(in crate::views) conflict_color: Color32,
    /// The names of the mods by their ids.
    pub(in crate::views) names: &'a BTreeMap<String, String>,
}

impl<'a> TableLook<'a>
{
    /// The name of a mod, or its id where it has no name.
    fn name<'text>(&self, id: &'text str) -> &'text str
    where
        'a: 'text,
    {
        return self.names.get(id).map_or(id, String::as_str);
    }
}

/// Show `rows` under the headings of `columns`.
pub(in crate::views) fn viewer_table(ui: &mut egui::Ui, columns: &[ViewerColumn], rows: &[ViewerRow<'_>], look: TableLook<'_>)
{
    let columns = telling_columns(columns, rows);
    let widths = column_widths(&columns, ui.available_width());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::hover());
        for (column, cell) in columns.iter().zip(cells_of(head, &widths))
        {
            let mut ui = cell_ui(ui, cell);
            let label = Label::new(theme::muted(&ui, column.label.as_str())).truncate().selectable(false);
            hinted(ui.add(label), &column.hint);
        }
        ui.painter().hline(head.x_range(), head.bottom(), egui::Stroke::new(1.0_f32, colors(ui).line));
        for (index, row) in rows.iter().take(ROW_CAP).enumerate()
        {
            let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
            if !ui.is_rect_visible(place)
            {
                continue;
            }
            let fill = match (response.hovered(), index % 2 == 1)
            {
                (true, _) => colors(ui).hovered,
                (false, true) => ui.visuals().faint_bg_color,
                (false, false) => Color32::TRANSPARENT,
            };
            ui.painter().rect_filled(place, ROW_CORNER, fill);
            for (column, cell) in columns.iter().zip(cells_of(place, &widths))
            {
                table_cell(&mut cell_ui(ui, cell), column, row, look);
            }
            response.context_menu(|ui| {
                if ui.button("Copy the path").clicked()
                {
                    ui.ctx().copy_text(row.entry.target.clone());
                    ui.close_menu();
                }
            });
        }
    });
    let hidden = rows.len().saturating_sub(ROW_CAP);
    if hidden > 0
    {
        ui.weak(format!("{hidden} more files not shown"));
    }
}

/// The columns that tell the rows apart. One that is empty in every row, or
/// says the same in all of them, only takes room from the paths.
fn telling_columns<'a>(columns: &'a [ViewerColumn], rows: &[ViewerRow<'_>]) -> Vec<&'a ViewerColumn>
{
    let has_shared = rows.iter().any(|row| return row.entry.is_conflict());
    let has_kinds = rows.iter().zip(rows.iter().skip(1)).any(|(row, next)| return row.entry.category != next.entry.category);
    return columns
        .iter()
        .filter(|column| {
            return match column.kind
            {
                ViewerColumnKind::Category => has_kinds,
                ViewerColumnKind::Overwrites => has_shared,
                ViewerColumnKind::Target | ViewerColumnKind::Winner | ViewerColumnKind::Companions => true,
            };
        })
        .collect();
}

/// How wide each column is, so that together they fill `room`.
fn column_widths(columns: &[&ViewerColumn], room: f32) -> Vec<f32>
{
    let share_of = |column: &ViewerColumn| {
        return match column.kind
        {
            ViewerColumnKind::Category => 0.0,
            ViewerColumnKind::Target => PATH_SHARE,
            ViewerColumnKind::Winner | ViewerColumnKind::Companions | ViewerColumnKind::Overwrites => 1.0,
        };
    };
    let shares: f32 = columns.iter().map(|column| return share_of(column)).sum();
    let fixed: f32 = columns.iter().map(|column| return CELL_GAP + if share_of(column) > 0.0 { 0.0 } else { KIND_WIDTH }).sum();
    let left = (room - 2.0 * ROW_MARGIN + CELL_GAP - fixed).max(0.0);
    return columns
        .iter()
        .map(|column| {
            let share = share_of(column);
            return if share > 0.0 { left * share / shares } else { KIND_WIDTH };
        })
        .collect();
}

fn cells_of(row: Rect, widths: &[f32]) -> impl Iterator<Item = Rect>
{
    let mut left = row.left() + ROW_MARGIN;
    return widths.iter().map(move |width| {
        let cell = Rect::from_min_size(pos2(left, row.top()), vec2(*width, row.height()));
        left += width + CELL_GAP;
        return cell;
    });
}

fn cell_ui(ui: &mut egui::Ui, cell: Rect) -> egui::Ui
{
    return ui.new_child(UiBuilder::new().max_rect(cell).layout(egui::Layout::left_to_right(egui::Align::Center)));
}

fn table_cell(ui: &mut egui::Ui, column: &ViewerColumn, row: &ViewerRow<'_>, look: TableLook<'_>)
{
    let entry = row.entry;
    match column.kind
    {
        ViewerColumnKind::Category =>
        {
            let kind = theme::muted(ui, entry.category.short_label());
            let shown = ui.add(Label::new(kind).truncate().selectable(false));
            if column.hint.is_empty() { hinted(shown, &entry.category.label()) } else { hinted(shown, &column.hint) }
        }
        ViewerColumnKind::Target =>
        {
            let path = path_in(ui, &entry.target, ui.available_width());
            ui.add(Label::new(path).truncate().selectable(false)).on_hover_text(&entry.target);
        }
        ViewerColumnKind::Winner =>
        {
            let winner = entry.winner();
            let color = if entry.is_conflict() { look.conflict_color } else { colors(ui).text };
            let name = egui::RichText::new(look.name(winner)).color(color);
            let shown = ui.add(Label::new(name).truncate().selectable(false));
            if entry.is_conflict() { hinted(shown, &column.hint) } else { hinted(shown, winner) }
        }
        ViewerColumnKind::Companions =>
        {
            let names: Vec<&str> = row.companions.iter().map(|companion| return base_name(&companion.target)).collect();
            let paths: Vec<&str> = row.companions.iter().map(|companion| return companion.target.as_str()).collect();
            listed(ui, &names, &paths.join("\n"));
        }
        ViewerColumnKind::Overwrites =>
        {
            let winner = entry.winner();
            let covered = entry.providers.iter().filter(|id| return entry.is_conflict() && id.as_str() != winner);
            let names: Vec<&str> = covered.map(|id| return look.name(id)).collect();
            listed(ui, &names, &names.join("\n"));
        }
    }
}

/// The path with its folders behind its name in weight. Where it does not fit,
/// folders go from its front: the end tells what the file is. The folder the
/// file is in loses letters before it goes as a whole.
fn path_in(ui: &egui::Ui, target: &str, room: f32) -> egui::text::LayoutJob
{
    let (mut folders, file) = target.rsplit_once('/').unwrap_or(("", target));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let (quiet, text) = (colors(ui).muted, colors(ui).text);
    let mut start = "";
    loop
    {
        let mut path = egui::text::LayoutJob::default();
        let format = |color: Color32| return egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
        if !folders.is_empty() || !start.is_empty()
        {
            let end = if folders.is_empty() && start.ends_with('/') { "" } else { "/" };
            path.append(&format!("{start}{folders}{end}"), 0.0, format(quiet));
        }
        path.append(file, 0.0, format(text));
        let is_fitting = ui.fonts(|fonts| return fonts.layout_job(path.clone())).size().x <= room;
        if is_fitting || folders.is_empty()
        {
            return path;
        }
        (start, folders) = match folders.split_once('/')
        {
            Some((_, rest)) => ("…/", rest),
            None => ("…", without_first_letter(folders)),
        };
    }
}

fn without_first_letter(text: &str) -> &str
{
    let mut letters = text.chars();
    letters.next();
    return letters.as_str();
}

/// The names in one cell, or a dash when there are none.
fn listed(ui: &mut egui::Ui, names: &[&str], hint: &str)
{
    if names.is_empty()
    {
        ui.weak(NOTHING);
        return;
    }
    hinted(ui.add(Label::new(names.join(", ")).truncate().selectable(false)), hint);
}

fn hinted(response: egui::Response, hint: &str)
{
    if !hint.is_empty()
    {
        response.on_hover_text(hint);
    }
}

/// The last path segment of a forward-slash target (its file name).
fn base_name(target: &str) -> &str
{
    return target.rsplit('/').next().unwrap_or(target);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::model::ContentCategory;
    use crate::planning::ContentEntry;
    use crate::prelude::FixtureValue;

    #[test]
    fn the_columns_fill_the_page_and_never_more()
    {
        let columns = ViewerColumn::defaults();
        let columns: Vec<&ViewerColumn> = columns.iter().collect();
        for room in [300.0, 560.0, 1400.0]
        {
            let widths = column_widths(&columns, room);
            let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(room, ROW_HEIGHT));
            let last = cells_of(row, &widths).last().expect("a column");
            assert!((last.right() - (room - ROW_MARGIN)).abs() < 0.01, "{room}: {last:?}");
        }
    }

    #[test]
    fn a_column_that_says_the_same_in_every_row_is_left_out()
    {
        let entry = |category: &str, providers: &[&str]| {
            return ContentEntry {
                target: "data/a.cfg".to_string(),
                category: ContentCategory::parse(category).fixture("a category id"),
                providers: providers.iter().map(|id| return id.to_string()).collect(),
                claims: Vec::new(),
            };
        };
        let columns = ViewerColumn::defaults();
        let shown = |entries: &[ContentEntry]| -> Vec<ViewerColumnKind> {
            let rows: Vec<ViewerRow<'_>> = entries.iter().map(ViewerRow::alone).collect();
            return telling_columns(&columns, &rows).iter().map(|column| return column.kind).collect();
        };
        let alike = shown(&[entry("data", &["a"]), entry("data", &["b"])]);
        assert!(!alike.contains(&ViewerColumnKind::Category) && !alike.contains(&ViewerColumnKind::Overwrites), "{alike:?}");
        assert!(alike.contains(&ViewerColumnKind::Target) && alike.contains(&ViewerColumnKind::Winner), "{alike:?}");
        let mixed = shown(&[entry("data", &["a"]), entry("audio", &["a", "b"])]);
        assert!(mixed.contains(&ViewerColumnKind::Category) && mixed.contains(&ViewerColumnKind::Overwrites), "{mixed:?}");
    }

    #[test]
    fn a_long_path_loses_its_first_folders_and_keeps_its_name()
    {
        let shown = |room: f32| {
            let mut text = String::new();
            // With the fonts of a window: without them every path has no width.
            let _ = egui::Context::default().run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    text = path_in(ui, "modloader/some_long_folder/data/handling.cfg", room).text;
                });
            });
            return text;
        };
        assert_eq!(shown(2000.0), "modloader/some_long_folder/data/handling.cfg");
        assert_eq!(shown(1.0), "…/handling.cfg");
        let between = shown(160.0);
        assert!(between.starts_with("…/") && between.ends_with("data/handling.cfg"), "{between}");
        let within = shown(110.0);
        assert!(within.starts_with('…') && within.ends_with("a/handling.cfg"), "the end of the last folder stays: {within}");
    }
}
