//! How the game's percentage and the checklist grew over the saves of the save
//! set: a point for each save. Where the page is narrow it is folded in until
//! somebody wants to see it.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::super::cards::{card, heading};
use super::super::hint::{Explained, Hint, hint_below};
use super::super::hints;
use super::super::local_datetime;
use super::super::icons::{Icon, icon_button};
use super::super::moments::{AxisDays, day_of};
use super::super::super::window::{Checklist, HistoryPanelState, SavePlace, SincePanelState};
use super::super::page_parts::thousands;
use super::super::save_picker::{dated, readable_name};
use crate::workspace::{HistoryProgress, ProgressAtSave, SaveHistory};

const CHART_HEIGHT: f32 = 170.0;
const LARGEST_WIDTH: f32 = 1100.0;

/// The room for the percentages at the left, and for the days below.
const AXIS_WIDTH: f32 = 42.0;
const DAYS_HEIGHT: f32 = 20.0;
const TOP_MARGIN: f32 = 10.0;
const SIDE_MARGIN: f32 = 12.0;

const AXIS_FONT: f32 = 11.0;

/// The gap between the lines of the card.
const LINE_GAP: f32 = 6.0;

/// In a column narrower than this the names of the lines stand below each other.
const LEGEND_IN_A_ROW: f32 = 480.0;

/// The least part of the scale the chart shows, so that one item does not look
/// like a leap.
const SMALLEST_SPAN: f32 = 20.0;

/// The percentages are marked every ten, or every twenty on a long scale.
const MARK_STEP: f32 = 10.0;
const LONG_SPAN: f32 = 60.0;

/// How many changed items a point's hint names, and how many of the saves that
/// are left out.
const NAMED_ITEMS: usize = 8;

/// The room of a mark before its name in the legend.
const LEGEND_MARK: f32 = 18.0;

/// Above this many saves the points are drawn smaller.
const MANY_SAVES: usize = 60;

/// How far the hint of a point stays away from the pointer.
const BESIDE_POINTER: f32 = 24.0;

/// One of the two lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line
{
    Game,
    Checklist,
}

impl Line
{
    fn color(self, is_dark: bool) -> Color32
    {
        return match (self, is_dark)
        {
            (Line::Game, true) => Color32::from_rgb(51, 140, 237),
            (Line::Game, false) => Color32::from_rgb(37, 125, 224),
            (Line::Checklist, true) => Color32::from_rgb(0, 168, 136),
            (Line::Checklist, false) => Color32::from_rgb(0, 184, 148),
        };
    }

    fn hint(self) -> &'static Hint
    {
        return match self
        {
            Line::Game => &hints::story::LINE_GAME,
            Line::Checklist => &hints::story::LINE_CHECKLIST,
        };
    }

    fn name(self) -> &'static str
    {
        return self.hint().name;
    }

    /// The height of a save on it, in percent.
    fn value(self, save: &ProgressAtSave) -> Option<f32>
    {
        return match self
        {
            // cast: allow a percentage needs no more precision than f32
            Line::Game => save.game_percent.as_ref().map(|(percent, _)| return *percent as f32),
            Line::Checklist => Some(super::super::progress_marks::share_of(save.done, save.total) * 100.0),
        };
    }
}

/// Which saves of the chart stand out.
struct Marked
{
    shown: Option<usize>,
    compared: Option<usize>,
}

impl Marked
{
    fn of(progress: &HistoryProgress, history: &SaveHistory, shown: Option<&SavePlace>, compared: Option<&SavePlace>) -> Self
    {
        let position = |save: Option<&SavePlace>| {
            let content = history.content_of(save?)?;
            return progress.saves.iter().position(|at| return at.kept.content == content);
        };
        return Self { shown: position(shown), compared: position(compared) };
    }
}

/// The fold and, when it is open, the chart in it. A click on a point compares
/// the shown save with that one.
pub(super) fn progress_over_saves(
    ui: &mut egui::Ui,
    state: &mut HistoryPanelState,
    since: &mut SincePanelState,
    checklist: &Checklist,
    history: Option<&SaveHistory>,
)
{
    let Some(history) = history else
    {
        return;
    };
    card(ui, |ui| chart_rows(ui, state, since, checklist, history));
}

fn chart_rows(
    ui: &mut egui::Ui,
    state: &mut HistoryPanelState,
    since: &mut SincePanelState,
    checklist: &Checklist,
    history: &SaveHistory,
)
{
    ui.spacing_mut().item_spacing.y = LINE_GAP;
    ui.horizontal(|ui| {
        heading(ui, Icon::Telemetry, &hints::story::HISTORY);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let hidden = (Icon::ChevronDown, &hints::story::CHART_SHOW);
            let (icon, hint) = if state.is_open { (Icon::ChevronUp, &hints::story::CHART_HIDE) } else { hidden };
            if icon_button(ui, icon, hint).clicked()
            {
                state.is_open = !state.is_open;
                state.chosen = Some(state.is_open);
            }
            // In the heading it moves nothing when the reading ends.
            if state.is_open && state.is_loading()
            {
                ui.spinner().explained(&hints::story::READING_SAVES);
            }
        });
    });
    if !state.is_open
    {
        return;
    }
    if let Some(error) = &state.error
    {
        ui.weak(format!("The saves could not be read: {error}")).explained(&hints::story::HISTORY);
    }
    let Some(progress) = &state.shown else
    {
        if state.is_loading()
        {
            ui.weak("Reading the saves...").explained(&hints::story::READING_SAVES);
        }
        return;
    };
    // Only a save of the history has saves before it to be compared with.
    let shown = Some(&checklist.save.place).filter(|place| return history.content_of(place).is_some());
    if progress.saves.len() > 1
    {
        let marked = Marked::of(progress, history, shown, since.shown.as_ref().map(|since| return &since.save));
        legend(ui, progress, marked.shown, checklist.has_own_marks);
        if let Some(clicked) = chart(ui, progress, &marked, shown.is_some())
        {
            let save = progress.saves.get(clicked).map(|save| return save.kept.place.clone());
            since.choose(save.filter(|_| return marked.shown != Some(clicked)));
        }
    }
    else
    {
        let one = || return format!("There is one save of this playthrough so far, in {}. The chart starts with the second.", history.source.in_words());
        ui.weak(progress.why_empty(&history.source).unwrap_or_else(one)).explained(&hints::story::HISTORY);
    }
    left_out(ui, progress);
}

/// The names of the lines, with where they stand in the newest save. The
/// figures above are those of the save at `shown`.
fn legend(ui: &mut egui::Ui, progress: &HistoryProgress, shown: Option<usize>, has_own_marks: bool)
{
    let Some(newest) = progress.saves.last() else
    {
        return;
    };
    let is_newest_shown = shown == Some(progress.saves.len().saturating_sub(1));
    let is_in_a_row = ui.available_width() >= LEGEND_IN_A_ROW;
    let layout = if is_in_a_row
    {
        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)
    }
    else
    {
        egui::Layout::top_down(egui::Align::Min)
    };
    let room = vec2(ui.available_width(), 0.0);
    ui.allocate_ui_with_layout(room, layout, |ui| {
        if is_in_a_row
        {
            ui.add_space(AXIS_WIDTH);
        }
        for line in [Line::Game, Line::Checklist]
        {
            let Some(value) = line.value(newest) else
            {
                continue;
            };
            let figure = match (line, &newest.game_percent)
            {
                (Line::Game, Some((_, text))) => format!("{text}%"),
                _ => format!("{value:.2}%"),
            };
            let color = line.color(ui.visuals().dark_mode);
            legend_entry(ui, line.hint(), &figure, |painter, center| {
                let reach = LEGEND_MARK / 2.0;
                painter.hline(center.x - reach..=center.x + reach, center.y, Stroke::new(2.0_f32, color));
                painter.circle_filled(center, 4.0, color);
            });
        }
        if progress.saves.iter().any(|save| return save.kept.is_edited)
        {
            let color = ui.visuals().text_color();
            legend_entry(ui, &hints::story::EDITED_SAVE, "", |painter, center| {
                painter.add(diamond(center, 5.0, Color32::TRANSPARENT, Stroke::new(1.5_f32, color)));
            });
        }
    });
    if !is_newest_shown
    {
        let words = egui::RichText::new("The figures are those of the newest save in the chart, not of the one shown above.").weak();
        ui.add(egui::Label::new(words).wrap()).explained(&hints::story::NEWEST_FIGURES);
    }
    if has_own_marks
    {
        ui.weak("The chart is without your own marks: no save holds them.").explained(&hints::story::WITHOUT_MARKS);
    }
}

/// A name of the legend behind its mark, as one piece: a narrow window puts all
/// of it on the next line.
fn legend_entry(ui: &mut egui::Ui, hint: &Hint, figure: &str, mark: impl FnOnce(&egui::Painter, Pos2))
{
    let name = hint.name;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let format = |color: Color32| return egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut text = egui::text::LayoutJob::default();
    text.append(name, 0.0, format(ui.visuals().text_color()));
    text.append(figure, 5.0, format(ui.visuals().strong_text_color()));
    let text = ui.fonts(|fonts| return fonts.layout_job(text));
    let size = vec2(LEGEND_MARK + 16.0 + text.size().x, text.size().y);
    let (cell, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| {
        return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{name} {figure}"));
    });
    mark(ui.painter(), pos2(cell.left() + LEGEND_MARK / 2.0, cell.center().y));
    ui.painter().galley(pos2(cell.left() + LEGEND_MARK + 6.0, cell.top()), text, ui.visuals().text_color());
    response.explained(hint.now(if figure.is_empty() { String::new() } else { format!("{figure} in the newest save of the chart.") }));
}

/// Where the values of the chart lie on the screen.
struct Plot
{
    area: Rect,
    low: f32,
    high: f32,
    count: usize,
}

impl Plot
{
    fn new(area: Rect, progress: &HistoryProgress) -> Self
    {
        let values = progress.saves.iter().flat_map(|save| {
            return [Line::Game, Line::Checklist].into_iter().filter_map(|line| return line.value(save));
        });
        let (low, high) = scale_of(values);
        return Self { area, low, high, count: progress.saves.len() };
    }

    fn x(&self, index: usize) -> f32
    {
        let last = as_length(self.count.saturating_sub(1)).max(1.0);
        return self.area.left() + self.area.width() * as_length(index) / last;
    }

    fn y(&self, percent: f32) -> f32
    {
        let share = (percent - self.low) / (self.high - self.low);
        return self.area.bottom() - self.area.height() * share;
    }

    /// The save nearest to a place on the screen.
    fn nearest(&self, x: f32) -> Option<usize>
    {
        return (0..self.count).min_by(|left, right| {
            return (self.x(*left) - x).abs().total_cmp(&(self.x(*right) - x).abs());
        });
    }
}

/// The percentages from which and to which the chart goes, in whole tens.
fn scale_of(values: impl Iterator<Item = f32>) -> (f32, f32)
{
    let (low, high) = values.fold((f32::MAX, f32::MIN), |(low, high), value| return (low.min(value), high.max(value)));
    if low > high
    {
        return (0.0, 100.0);
    }
    let low = ((low / MARK_STEP).floor() * MARK_STEP).clamp(0.0, 100.0 - SMALLEST_SPAN);
    let high = ((high / MARK_STEP).ceil() * MARK_STEP).clamp(low + SMALLEST_SPAN, 100.0);
    return (low, high);
}

/// A count as a length on the screen.
fn as_length(count: usize) -> f32
{
    return f32::from(u16::try_from(count).unwrap_or(u16::MAX));
}

fn diamond(center: Pos2, reach: f32, fill: Color32, stroke: Stroke) -> Shape
{
    let corners = [
        pos2(center.x, center.y - reach),
        pos2(center.x + reach, center.y),
        pos2(center.x, center.y + reach),
        pos2(center.x - reach, center.y),
    ];
    return Shape::convex_polygon(corners.to_vec(), fill, stroke);
}

/// Draw the lines. Returns the save whose point was clicked.
fn chart(ui: &mut egui::Ui, progress: &HistoryProgress, marked: &Marked, can_compare: bool) -> Option<usize>
{
    let width = ui.available_width().min(LARGEST_WIDTH);
    let sense = if can_compare { egui::Sense::click() } else { egui::Sense::hover() };
    let (cell, response) = ui.allocate_exact_size(vec2(width, CHART_HEIGHT), sense);
    let area = Rect::from_min_max(
        pos2(cell.left() + AXIS_WIDTH, cell.top() + TOP_MARGIN),
        pos2(cell.right() - SIDE_MARGIN, cell.bottom() - DAYS_HEIGHT),
    );
    let plot = Plot::new(area, progress);
    let painter = ui.painter_at(cell);
    axes(ui, &painter, &plot, progress);
    span_compared(ui, &painter, &plot, marked);
    let pointer = response.hover_pos();
    let hovered = pointer.and_then(|pointer| return plot.nearest(pointer.x));
    if let Some(hovered) = hovered
    {
        let guide = Stroke::new(1.0_f32, ui.visuals().weak_text_color());
        painter.vline(plot.x(hovered), area.y_range(), guide);
    }
    for line in [Line::Checklist, Line::Game]
    {
        draw_line(ui, &painter, &plot, progress, line, marked, hovered);
    }
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Other, true, spoken(progress)));
    let Some((pointer, hovered)) = pointer.zip(hovered) else
    {
        response.explained(&hints::story::HISTORY);
        return None;
    };
    let save = progress.saves.get(hovered)?;
    let mut near = response;
    // The hint stands where the pointer is, for the chart is large.
    near.rect = Rect::from_center_size(pointer, Vec2::splat(BESIDE_POINTER));
    let near = match (pointer.x < area.left() - BESIDE_POINTER / 2.0, pointer.y > area.bottom())
    {
        (true, _) => near.explained(&hints::story::CHART_SCALE),
        (false, true) => near.explained(&hints::story::CHART_DAYS),
        (false, false) => near.explained_by(|ui| point_hint(ui, save, can_compare.then_some(marked.shown == Some(hovered)))),
    };
    if can_compare
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    return near.clicked().then_some(hovered);
}

/// The percentages at the left with a faint line each, and the days below.
fn axes(ui: &egui::Ui, painter: &egui::Painter, plot: &Plot, progress: &HistoryProgress)
{
    let font = FontId::proportional(AXIS_FONT);
    let color = ui.visuals().weak_text_color();
    let faint = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6));
    let step = if plot.high - plot.low > LONG_SPAN { MARK_STEP * 2.0 } else { MARK_STEP };
    let mut percent = plot.low;
    while percent <= plot.high
    {
        let y = plot.y(percent);
        painter.hline(plot.area.x_range(), y, faint);
        painter.text(pos2(plot.area.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{percent:.0}%"), font.clone(), color);
        percent += step;
    }
    // Each day once, where its first save is and the day before leaves room.
    let mut free_from = f32::MIN;
    let mut day_before = String::new();
    let mut axis = AxisDays::from_today();
    for (index, save) in progress.saves.iter().enumerate()
    {
        let day = day_of(save.kept.written_unix);
        if day == day_before
        {
            continue;
        }
        day_before.clone_from(&day);
        let galley = painter.layout_no_wrap(axis.label(&day), font.clone(), color);
        let x = (plot.x(index) - galley.size().x / 2.0).clamp(plot.area.left() - AXIS_WIDTH, painter.clip_rect().right() - galley.size().x);
        if x < free_from
        {
            continue;
        }
        free_from = x + galley.size().x + 12.0;
        axis.wrote(&day);
        painter.vline(plot.x(index), plot.area.bottom()..=plot.area.bottom() + 4.0, faint);
        painter.galley(pos2(x, plot.area.bottom() + 5.0), galley, color);
    }
}

/// Shade the way from the save that is compared with to the shown one.
fn span_compared(ui: &egui::Ui, painter: &egui::Painter, plot: &Plot, marked: &Marked)
{
    if let (Some(shown), Some(compared)) = (marked.shown, marked.compared)
    {
        let (from, to) = (plot.x(shown.min(compared)), plot.x(shown.max(compared)));
        let span = Rect::from_x_y_ranges(from..=to, plot.area.y_range());
        painter.rect_filled(span, 0.0, ui.visuals().selection.bg_fill.gamma_multiply(0.25));
    }
}

fn draw_line(
    ui: &egui::Ui,
    painter: &egui::Painter,
    plot: &Plot,
    progress: &HistoryProgress,
    line: Line,
    marked: &Marked,
    hovered: Option<usize>,
)
{
    let color = line.color(ui.visuals().dark_mode);
    let ground = ui.visuals().panel_fill;
    let points: Vec<(usize, Pos2, bool)> = progress
        .saves
        .iter()
        .enumerate()
        .filter_map(|(index, save)| {
            let value = line.value(save)?;
            return Some((index, pos2(plot.x(index), plot.y(value)), save.kept.is_edited));
        })
        .collect();
    painter.add(Shape::line(points.iter().map(|(_, at, _)| return *at).collect(), Stroke::new(2.0_f32, color)));
    let size = if plot.count > MANY_SAVES { 2.5 } else { 4.0 };
    for (index, at, is_edited) in points
    {
        let stands_out = hovered == Some(index) || marked.shown == Some(index) || marked.compared == Some(index);
        let reach = if stands_out { size + 2.0 } else { size };
        // A ring in the color of the ground keeps crossing lines apart.
        painter.circle_filled(at, reach + 1.5, ground);
        if is_edited
        {
            painter.add(diamond(at, reach + 1.5, ground, Stroke::new(2.0_f32, color)));
        }
        else
        {
            painter.circle_filled(at, reach, color);
        }
        if marked.shown == Some(index)
        {
            painter.circle_stroke(at, reach + 2.5, Stroke::new(1.5_f32, ui.visuals().strong_text_color()));
        }
    }
}

/// All there is to say of one save. `is_shown` is `None` when no save can be
/// compared from here.
fn point_hint(ui: &mut egui::Ui, save: &ProgressAtSave, is_shown: Option<bool>)
{
    ui.strong(local_datetime(save.kept.written_unix));
    if let Some(name) = readable_name(&save.kept.place.file_name())
    {
        ui.weak(name);
    }
    if let Some((_, percent)) = &save.game_percent
    {
        ui.label(format!("{}: {percent}%", Line::Game.name()));
    }
    ui.label(format!("{}: {} of {}", Line::Checklist.name(), thousands(save.done), thousands(save.total)));
    if let Some(needed) = &save.needed
    {
        ui.label(format!("What the game counts: {} of {}", needed.done, needed.total));
    }
    if save.kept.is_edited
    {
        ui.label("Made by an edit in the manager");
    }
    for line in changed_lines(save)
    {
        ui.weak(line);
    }
    if let Some(is_shown) = is_shown
    {
        ui.weak(if is_shown
        {
            "This is the save shown now. Click to compare it with the one before."
        }
        else
        {
            "Click to compare the shown save with this one."
        });
    }
}

/// What was done at a save, the first few items by name.
fn changed_lines(save: &ProgressAtSave) -> Vec<String>
{
    let mut lines = Vec::new();
    for (title, done) in [("Done since the save before:", true), ("No longer done:", false)]
    {
        let items: Vec<_> = save.changed.iter().filter(|item| return item.is_done == done).collect();
        if items.is_empty()
        {
            continue;
        }
        lines.push(title.to_string());
        lines.extend(items.iter().take(NAMED_ITEMS).map(|item| return format!("  {}: {}", item.category, item.name)));
        if items.len() > NAMED_ITEMS
        {
            lines.push(format!("  and {} more", items.len().saturating_sub(NAMED_ITEMS)));
        }
    }
    return lines;
}

/// The saves that are not in the chart, and why.
fn left_out(ui: &mut egui::Ui, progress: &HistoryProgress)
{
    if progress.left_out.is_empty()
    {
        return;
    }
    let mut reasons: Vec<(&str, usize)> = Vec::new();
    for save in &progress.left_out
    {
        match reasons.iter_mut().find(|(reason, _)| return *reason == save.reason)
        {
            Some((_, count)) => *count = count.saturating_add(1),
            None => reasons.push((&save.reason, 1)),
        }
    }
    let line = ui.weak(match progress.left_out.len()
    {
        1 => "1 save is left out. Point here to see why.".to_string(),
        count => format!("{count} saves are left out. Point here to see why."),
    });
    line.explained_by(|ui| {
        for (reason, count) in &reasons
        {
            ui.strong(format!("{count}: {reason}"));
            for save in progress.left_out.iter().filter(|save| return save.reason == *reason).take(NAMED_ITEMS)
            {
                let kept = &save.kept;
                ui.weak(dated(kept.written_unix, &kept.place.file_name()));
            }
            if *count > NAMED_ITEMS
            {
                ui.weak(format!("and {} more", count.saturating_sub(NAMED_ITEMS)));
            }
        }
        hint_below(ui, &hints::story::LEFT_OUT);
    });
}

/// The chart in words, for who does not see it.
fn spoken(progress: &HistoryProgress) -> String
{
    let end = |save: Option<&ProgressAtSave>| {
        return save.map_or_else(String::new, |save| {
            let percent = save.game_percent.as_ref().map(|(_, text)| return format!("{text}%, ")).unwrap_or_default();
            return format!("{percent}{} of {} items on {}", thousands(save.done), thousands(save.total), day_of(save.kept.written_unix));
        });
    };
    return format!(
        "Progress over {} saves, from {} to {}",
        progress.saves.len(),
        end(progress.saves.first()),
        end(progress.saves.last())
    );
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_scale_has_whole_tens_and_is_never_steep()
    {
        let scale = |values: &[f32]| return scale_of(values.iter().copied());
        assert_eq!(scale(&[33.7, 36.0, 50.0]), (30.0, 50.0));
        assert_eq!(scale(&[36.1, 36.2]), (30.0, 50.0), "a small rise stays small");
        assert_eq!(scale(&[99.8, 100.0]), (80.0, 100.0));
        assert_eq!(scale(&[0.0, 0.0]), (0.0, 20.0));
        assert_eq!(scale(&[]), (0.0, 100.0));
    }

    #[test]
    fn every_save_has_a_place_of_its_own_that_a_click_finds()
    {
        let area = Rect::from_min_max(pos2(100.0, 0.0), pos2(300.0, 100.0));
        let plot = Plot { area, low: 0.0, high: 100.0, count: 5 };
        for index in 0..5
        {
            assert_eq!(plot.nearest(plot.x(index)), Some(index));
        }
        assert_eq!(plot.nearest(-50.0), Some(0));
        assert_eq!(plot.nearest(9000.0), Some(4));
        assert!(plot.y(100.0) < plot.y(0.0), "more is higher up");
    }
}
