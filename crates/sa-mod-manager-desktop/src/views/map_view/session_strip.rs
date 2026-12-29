//! The times of playing as a row of bars, the last at the right, each as high as
//! much was done in it. A click or a drag over them goes from one to another.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, pos2, vec2};
use super::super::motion::time_for;
use super::painted_sign::at_pointer;
use super::super::completion_tab::session_list::session_hint;
use super::super::fact_table::HINT_WIDTH;
use super::super::hint::{Explained, are_names_only};
use super::super::hints;
use super::super::moments::{day_named, moment_named};
use super::super::super::theme::{self, colors};
use crate::workspace::SessionProgress;

const BARS_HEIGHT: f32 = 34.0;
const DAYS_HEIGHT: f32 = 15.0;

/// From one bar to the next, with the room between them in it.
const LEAST_STEP: f32 = 6.0;
const MOST_STEP: f32 = 30.0;
const GAP: f32 = 2.0;

/// A time that brought nothing has a bar too, and one with little can be told from it.
const EMPTY_HEIGHT: f32 = 3.0;
const LEAST_HEIGHT: f32 = 7.0;

/// How long a bar takes to come out, in seconds.
const COMING_OUT: f32 = 0.15;

/// Which of them are drawn: as many as fit, with the shown one among them.
fn in_sight(count: usize, at: usize, fitting: usize) -> std::ops::Range<usize>
{
    if count <= fitting
    {
        return 0..count;
    }
    let first = at.saturating_sub(fitting / 2).min(count.saturating_sub(fitting));
    return first..first.saturating_add(fitting);
}

/// How high the bar of a time is that brought so much, where the most was `most`.
fn height_of(done: usize, most: usize) -> f32
{
    if done == 0
    {
        return EMPTY_HEIGHT;
    }
    // cast: allow the number of items is far below what an f32 counts
    let share = done as f32 / most.max(1) as f32;
    // One long evening would press all others flat: the root lets them be told apart.
    return LEAST_HEIGHT + share.sqrt() * (BARS_HEIGHT - LEAST_HEIGHT);
}

/// Draw it. Returns the number of the one that was picked.
pub(super) fn session_strip(ui: &mut egui::Ui, each: &[SessionProgress], at: usize) -> Option<usize>
{
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), BARS_HEIGHT + DAYS_HEIGHT), Sense::click_and_drag());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, "Your sessions"));
    // cast: allow the number of bars is far below what an f32 counts
    let fitting = (area.width() / LEAST_STEP).max(1.0) as usize;
    let shown = in_sight(each.len(), at, fitting);
    // cast: allow as above
    let step = (area.width() / shown.len().max(1) as f32).clamp(LEAST_STEP, MOST_STEP);
    let numbered = || return each.iter().enumerate().skip(shown.start).take(shown.len());
    let most = numbered().map(|(_, session)| return session.done().count()).max().unwrap_or(0);
    let floor = area.top() + BARS_HEIGHT;
    let cells: Vec<(usize, Rect)> = numbered()
        .zip(0_u16..)
        .map(|((number, _), place)| {
            let left = area.left() + f32::from(place) * step;
            return (number, Rect::from_min_max(pos2(left, area.top()), pos2(left + step, area.bottom())));
        })
        .collect();
    let under = |pointer: egui::Pos2| {
        // Beyond the last bar is the last one, so that a drag need not stop on it.
        let cell = cells.iter().rev().find(|(_, cell)| return cell.left() <= pointer.x).or(cells.first());
        return cell.map(|(number, _)| return *number);
    };
    let pointed = response.hover_pos().and_then(under);
    let colors = colors(ui);
    let quiet = theme::mixed(colors.surface, colors.done, 0.42);
    for ((number, session), (_, cell)) in numbered().zip(&cells)
    {
        let done = session.done().count();
        let bar = Rect::from_min_max(pos2(cell.left(), floor - height_of(done, most)), pos2(cell.right() - GAP, floor));
        let (away, whole) = if done > 0 { (quiet, colors.done) } else { (colors.line, colors.muted) };
        let out = ui.ctx().animate_bool_with_time(response.id.with(session.first_unix), number == at || pointed == Some(number), time_for(ui.ctx(), COMING_OUT));
        ui.painter().rect_filled(bar, CornerRadius::same(1), theme::mixed(away, whole, out));
        if number == at
        {
            let mark = Rect::from_min_max(pos2(bar.left(), floor + 2.0), pos2(bar.right(), floor + 4.0));
            ui.painter().rect_filled(mark, CornerRadius::same(1), colors.accent);
        }
    }
    let ends = [(cells.first(), Align2::LEFT_BOTTOM), (cells.last(), Align2::RIGHT_BOTTOM)];
    write_days(ui, area, each, ends, colors.muted);
    let picked = response.interact_pointer_pos().and_then(under).filter(|number| return *number != at);
    if let Some(session) = pointed.and_then(|number| return each.get(number))
    {
        at_pointer(&response, ("session", session.first_unix)).explained_by(|ui| {
            ui.set_max_width(HINT_WIDTH);
            ui.label(theme::strong(ui, moment_named(session.started_unix()), theme::BODY_SIZE));
            session_hint(ui, session);
            if !are_names_only(ui.ctx())
            {
                ui.separator();
                ui.add(egui::Label::new(theme::muted(ui, hints::map::SESSION_BAR.what)).wrap());
            }
        });
    }
    return picked;
}

/// The day of the first bar and of the last, under them.
fn write_days(ui: &egui::Ui, area: Rect, each: &[SessionProgress], ends: [(Option<&(usize, Rect)>, Align2); 2], color: Color32)
{
    let mut before = String::new();
    let mut taken = area.left();
    for (cell, align) in ends
    {
        let Some((number, cell)) = cell else
        {
            continue;
        };
        let day = each.get(*number).map(|session| return day_named(session.started_unix())).unwrap_or_default();
        if day == before
        {
            continue;
        }
        let words = ui.painter().layout_no_wrap(day.clone(), FontId::proportional(theme::TINY_SIZE), color);
        // Few bars take less room than two days: the last one stands after the first.
        let left = if align == Align2::LEFT_BOTTOM { area.left() } else { (cell.right() - GAP - words.size().x).max(taken) };
        taken = left + words.size().x + 10.0;
        ui.painter().galley(pos2(left, area.bottom() - words.size().y), words, color);
        before = day;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_sessions;

    #[test]
    fn the_shown_one_is_always_in_sight()
    {
        assert_eq!(in_sight(5, 4, 10), 0..5);
        assert_eq!(in_sight(100, 99, 10), 90..100);
        assert_eq!(in_sight(100, 0, 10), 0..10);
        assert_eq!(in_sight(100, 50, 10), 45..55);
    }

    #[test]
    fn what_brought_more_stands_higher_and_nothing_can_be_told_from_little()
    {
        assert!(height_of(0, 40) < height_of(1, 40));
        assert!(height_of(1, 40) < height_of(10, 40));
        assert!((height_of(40, 40) - BARS_HEIGHT).abs() < 1e-4);
        assert!(height_of(0, 0) > 0.0);
    }

    #[test]
    fn a_click_and_a_drag_pick_the_bar_under_the_pointer()
    {
        let context = egui::Context::default();
        let sessions = sample_sessions();
        let mut picked = Vec::new();
        let mut frame = |events: Vec<egui::Event>| {
            let mut found = None;
            let mut strip = Rect::NOTHING;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 200.0))), events, ..egui::RawInput::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    strip = ui.available_rect_before_wrap();
                    found = session_strip(ui, &sessions, 2).or(found.take());
                });
            });
            picked.extend(found);
            return strip.min;
        };
        let corner = frame(Vec::new());
        let on = |number: f32| return pos2(corner.x + (number + 0.4) * MOST_STEP, corner.y + 20.0);
        let button = |pos: egui::Pos2, pressed: bool| {
            return egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        frame(vec![egui::Event::PointerMoved(on(0.0))]);
        // The hint comes a frame later, and lies over the bars until its size is known.
        frame(Vec::new());
        frame(Vec::new());
        frame(vec![button(on(0.0), true)]);
        frame(vec![egui::Event::PointerMoved(on(1.0))]);
        frame(vec![egui::Event::PointerMoved(on(2.0))]);
        frame(vec![button(on(2.0), false)]);
        picked.dedup();
        assert_eq!(picked, [0, 1], "the third is the one that is shown");
    }
}
