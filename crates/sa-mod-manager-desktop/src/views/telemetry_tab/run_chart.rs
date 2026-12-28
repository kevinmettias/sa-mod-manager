//! The runs of the game beside each other: how long each lasted and how it
//! ended, so that a row of crashes is seen at a glance.

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, Sense, Stroke, pos2, vec2};
use super::super::completion_tab::session_list::{gained_in_figures, session_hint};
use super::super::icons::Icon;
use super::super::moments::{AxisDays, day_of, lasting};
use super::super::page_parts::titled_card;
use super::super::local_datetime;
use super::super::super::window::PlayedRun;
use crate::theme::{self, colors};
use crate::workspace::SessionProgress;
use std::collections::BTreeMap;

/// The least height of the bars with their days, and the most that still reads as one row.
const CHART_HEIGHT: f32 = 132.0;
const MOST_CHART_HEIGHT: f32 = 280.0;
/// The title and the words above the bars, with the margins of the card.
const AROUND_THE_CHART: f32 = 96.0;
/// The room for the lengths at the left, and for the days below.
const AXIS_WIDTH: f32 = 52.0;
const DAYS_HEIGHT: f32 = 20.0;
/// The room over the longest bar, with what the run brought in it.
const HEADROOM: f32 = 20.0;
/// A step below this has no room for a figure over its bar.
const LEAST_FOR_FIGURES: f32 = 26.0;

const MOST_BAR: f32 = 38.0;
/// From one bar to the next at the least. Runs that do not fit are left out, the oldest first.
const LEAST_STEP: f32 = 9.0;
const MOST_STEP: f32 = 80.0;
/// The part of a step that the bar takes.
const BAR_SHARE: f32 = 0.7;
/// A run of a few seconds is still to be seen, and to be pointed at.
const LEAST_BAR: f32 = 5.0;

/// The room a day keeps from the one before it.
const DAY_ROOM: f32 = 14.0;

/// The lengths that the lines can be apart, in seconds, and how many lines there are at the most.
const STEPS: [u32; 9] = [60, 300, 600, 1200, 1800, 3600, 7200, 14400, 28800];
const MOST_LINES: u32 = 4;

/// How far apart the lines are for a longest run of so many seconds.
fn step_for(longest: u32) -> u32
{
    let fits = |step: &u32| return longest.div_ceil((*step).max(1)) <= MOST_LINES;
    return STEPS.into_iter().find(fits).unwrap_or(longest.div_ceil(MOST_LINES)).max(1);
}

fn seconds_of(run: &PlayedRun) -> u32
{
    return run.lasted.map_or(0, |lasted| return u32::try_from(lasted).unwrap_or(u32::MAX));
}

/// `Played 5 h 12 min in all, 58 min at the longest`.
fn in_all(runs: &[PlayedRun]) -> Option<String>
{
    let lengths = || return runs.iter().filter_map(|run| return run.lasted);
    let longest = lengths().max()?;
    let whole = lengths().fold(0_u64, u64::saturating_add);
    return Some(format!("{} in all, {} at the longest", lasting(whole), lasting(longest)));
}

/// The card with a bar for each run, the last at the right. It takes the height
/// of `room` as far as that makes sense. `brought` is what each run brought on the
/// checklist, by the time it began.
pub(in crate::views) fn run_chart(ui: &mut egui::Ui, title: &str, room: f32, runs: &[PlayedRun], brought: &BTreeMap<u64, SessionProgress>)
{
    let Some(in_all) = in_all(runs) else
    {
        return;
    };
    let height = (room - AROUND_THE_CHART).clamp(CHART_HEIGHT, MOST_CHART_HEIGHT);
    titled_card(ui, Icon::Telemetry, title, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(theme::muted(ui, in_all));
            let [played, ended_badly] = [colors(ui).accent, colors(ui).danger];
            legend(ui, played, "ended well");
            if runs.iter().any(|run| return run.has_failed)
            {
                legend(ui, ended_badly, "ended badly");
            }
            if runs.iter().any(|run| return run.lasted.is_none() && !run.has_failed)
            {
                legend(ui, colors(ui).faint, "length not known");
            }
            if runs.iter().any(|run| return run.is_now)
            {
                legend(ui, colors(ui).done, "playing now");
            }
        });
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        bars(ui, area, runs, brought);
    });
}

fn legend(ui: &mut egui::Ui, color: Color32, words: &str)
{
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (spot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(spot, 2.5, color);
        ui.label(theme::muted(ui, words));
    });
}

fn bars(ui: &mut egui::Ui, area: Rect, runs: &[PlayedRun], brought: &BTreeMap<u64, SessionProgress>)
{
    let ground = Rect::from_min_max(pos2(area.left() + AXIS_WIDTH, area.top()), pos2(area.right(), area.bottom() - DAYS_HEIGHT));
    // cast: allow the number of runs is far below what an f32 counts
    let fitting = (ground.width() / LEAST_STEP).max(1.0) as usize;
    let shown = runs.get(runs.len().saturating_sub(fitting)..).unwrap_or(runs);
    let longest = shown.iter().map(seconds_of).max().unwrap_or(0).max(1);
    let line_step = step_for(longest);
    // cast: allow a length in seconds needs no more precision than f32
    let height_of = |seconds: u32| return (ground.height() - HEADROOM) * (seconds as f32 / longest as f32);
    let colors = colors(ui);
    let font = FontId::proportional(theme::TINY_SIZE);
    let painter = ui.painter().clone();
    for seconds in (0..=longest).step_by(usize::try_from(line_step).unwrap_or(usize::MAX))
    {
        let height = ground.bottom() - height_of(seconds);
        painter.hline(ground.x_range(), height, Stroke::new(1.0_f32, theme::mixed(colors.surface, colors.line, 0.8)));
        if seconds > 0
        {
            let words = lasting(u64::from(seconds));
            painter.text(pos2(ground.left() - 8.0, height), egui::Align2::RIGHT_CENTER, words, font.clone(), colors.muted);
        }
    }
    // cast: allow as above
    let step = (ground.width() / shown.len().max(1) as f32).clamp(LEAST_STEP, MOST_STEP);
    let half = (step * BAR_SHARE).min(MOST_BAR) / 2.0;
    let mut day_before = String::new();
    let mut axis = AxisDays::from_today();
    let mut days_end = f32::NEG_INFINITY;
    let mut left = ground.left() + 4.0;
    for (index, run) in shown.iter().enumerate()
    {
        let middle = left + step / 2.0;
        left += step;
        let place = Rect::from_x_y_ranges((middle - step / 2.0)..=(middle + step / 2.0), ground.y_range());
        let response = ui.interact(place, ui.id().with(("run_bar", run.created_unix, index)), Sense::hover());
        let near = ui.ctx().animate_bool(response.id, response.hovered());
        if near > 0.0
        {
            painter.rect_filled(place, 4.0, colors.hovered.gamma_multiply(near));
        }
        let color = match (run.lasted, run.has_failed)
        {
            _ if run.is_now => colors.done,
            (_, true) => colors.danger,
            (Some(_), false) => colors.accent,
            (None, false) => colors.faint,
        };
        let height = height_of(seconds_of(run)).max(LEAST_BAR);
        let bar = Rect::from_min_max(pos2(middle - half, ground.bottom() - height), pos2(middle + half, ground.bottom()));
        // Rounded at the top only: a bar stands on the line.
        let corner = CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 };
        painter.rect_filled(bar, corner, theme::mixed(color, colors.text, 0.25 * near));
        let session = brought.get(&run.created_unix);
        if let Some(gained) = session.and_then(gained_in_figures).filter(|_| return step >= LEAST_FOR_FIGURES)
        {
            let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
            painter.text(pos2(middle, bar.top() - 3.0), egui::Align2::CENTER_BOTTOM, gained, font, colors.done);
        }
        response.on_hover_ui(|ui| {
            ui.strong(&run.told);
            if let Some(so_far) = run.lasted.filter(|_| return run.is_now)
            {
                ui.label(format!("{} so far", lasting(so_far)));
            }
            ui.label(&run.profile);
            ui.weak(local_datetime(run.created_unix));
            if let Some(session) = session
            {
                ui.separator();
                session_hint(ui, session);
            }
        });

        let day = day_of(run.created_unix);
        if day != day_before
        {
            let words = painter.layout_no_wrap(axis.label(&day), font.clone(), colors.muted);
            let start = middle - half;
            if start > days_end + DAY_ROOM && start + words.size().x <= ground.right()
            {
                days_end = start + words.size().x;
                axis.wrote(&day);
                painter.galley(pos2(start, ground.bottom() + 5.0), words, colors.muted);
            }
            day_before = day;
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn run(lasted: Option<u64>, has_failed: bool) -> PlayedRun
    {
        return PlayedRun { created_unix: 1_790_000_000, profile: "Main".to_string(), lasted, has_failed, told: "Played".to_string(), is_now: false };
    }

    #[test]
    fn a_few_lines_reach_over_the_longest_run()
    {
        assert_eq!(step_for(7), 60);
        assert_eq!(step_for(58 * 60), 1200, "20, 40 min");
        assert_eq!(step_for(5 * 3600), 7200);
        for longest in [1_u32, 59, 61, 3599, 86_400, 900_000]
        {
            assert!(longest.div_ceil(step_for(longest)) <= MOST_LINES, "{longest}");
        }
    }

    #[test]
    fn runs_without_a_length_are_drawn_and_counted_out()
    {
        assert_eq!(in_all(&[run(None, false)]), None, "nothing is known of how long");
        let runs = [run(Some(7), true), run(None, false), run(Some(3480), false)];
        assert_eq!(in_all(&runs).as_deref(), Some("58 min in all, 58 min at the longest"));
        let context = egui::Context::default();
        let drawn = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| run_chart(ui, "Runs", 0.0, &runs, &BTreeMap::new()));
        });
        assert!(!drawn.shapes.is_empty());
    }
}
