//! The runs of the game beside each other: how long each lasted and how it
//! ended, so that a row of crashes is seen at a glance.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, pos2, vec2};
use super::super::completion_tab::session_list::{gained_in_figures, session_hint};
use super::super::fact_table::HINT_WIDTH;
use super::super::hint::{Explained, Hint, Said, hint_below};
use super::super::hints;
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

const MOST_BAR: f32 = 38.0;
/// From one bar to the next at the least. Runs that do not fit are left out, the oldest first.
const LEAST_STEP: f32 = 9.0;
const MOST_STEP: f32 = 80.0;
/// The part of a step that the bar takes.
const BAR_SHARE: f32 = 0.7;
/// A run of a few seconds is still to be seen, and to be pointed at.
const LEAST_BAR: f32 = 5.0;

/// The room that the name of a day keeps from the one before it.
const DAY_ROOM: f32 = 14.0;

/// The room between the bars of two days, and where nothing was played for so many days.
const DAY_GAP: f32 = 7.0;
const PAUSE_GAP: f32 = 26.0;
const PAUSE_DAYS: u64 = 4;
const DAY: u64 = 86_400;

/// The lengths that the lines can be apart, in seconds, and how many lines there are at the most.
const STEPS: [u32; 9] = [60, 300, 600, 1200, 1800, 3600, 7200, 14400, 28800];
const MOST_LINES: u32 = 4;

/// A run of so many times the length of the next one is cut off.
const FAR_LONGER: u32 = 2;
/// How far below its top a bar is broken, and how wide the break is.
const BREAK_AT: f32 = 12.0;
const BREAK_WIDTH: f32 = 4.0;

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

/// The length at the top of the chart. One run that is far longer than every other, such
/// as a game that was left running over night, is cut off there, or the others would be
/// too low to be told apart.
fn top_of(runs: &[PlayedRun]) -> u32
{
    let mut lengths: Vec<u32> = runs.iter().map(seconds_of).collect();
    lengths.sort_unstable_by_key(|length| return std::cmp::Reverse(*length));
    let mut lengths = lengths.into_iter();
    let longest = lengths.next().unwrap_or(0).max(1);
    let next = lengths.next().unwrap_or(0);
    let is_alone = next > 0 && longest > next.saturating_mul(FAR_LONGER);
    // A quarter over the next one, so that the cut is not taken for its length.
    return if is_alone { next.saturating_add(next / 4) } else { longest };
}

/// How long all of them were together, in seconds.
pub(in crate::views) fn whole_time(runs: &[PlayedRun]) -> u64
{
    return runs.iter().filter_map(|run| return run.lasted).fold(0, u64::saturating_add);
}

/// `Usually 26 min, 2 h 10 min at the longest`: the run in the middle, which one night
/// that the game was left running does not move. None where no length is known.
fn how_long(runs: &[PlayedRun]) -> Option<String>
{
    let mut lengths: Vec<u64> = runs.iter().filter_map(|run| return run.lasted).collect();
    lengths.sort_unstable();
    let (longest, middle) = (lengths.last()?, lengths.get(lengths.len() / 2)?);
    return Some(match lengths.len()
    {
        1 => lasting(*longest),
        _ => format!("Usually {}, {} at the longest", lasting(*middle), lasting(*longest)),
    });
}

/// The card with a bar for each run, the last at the right. It takes the height
/// of `room` as far as that makes sense. The profile of a run is told as it is given.
/// `brought` is what each run brought on the checklist, by the time it began.
pub(in crate::views) fn run_chart<'a>(ui: &mut egui::Ui, title: impl Into<Said<'a>>, room: f32, runs: &[PlayedRun], brought: &BTreeMap<u64, SessionProgress>)
{
    let Some(how_long) = how_long(runs) else
    {
        return;
    };
    let height = (room - AROUND_THE_CHART).clamp(CHART_HEIGHT, MOST_CHART_HEIGHT);
    titled_card(ui, Icon::Telemetry, title, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(theme::muted(ui, how_long)).explained(&hints::telemetry::USUAL_LENGTH);
            let others = [
                (runs.iter().any(|run| return run.has_failed), colors(ui).danger, "ended badly", &hints::telemetry::LEGEND_FAILED),
                (runs.iter().any(|run| return run.lasted.is_none() && !run.has_failed), colors(ui).faint, "length not known", &hints::telemetry::LEGEND_UNKNOWN),
                (runs.iter().any(|run| return run.is_now), colors(ui).done, "playing now", &hints::telemetry::LEGEND_NOW),
            ];
            // One colour alone needs no words. How a time ended that only Steam has is
            // not known, so the usual colour does not say that it ended well.
            if others.iter().any(|(is_there, ..)| return *is_there)
            {
                legend(ui, colors(ui).accent, "played", &hints::telemetry::LEGEND_PLAYED);
            }
            // The figures over the bars, which no bar explains.
            if ui.data(|data| return data.get_temp(figures_id())).unwrap_or(false)
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let figure = ui.label(theme::strong(ui, "+3", theme::TINY_SIZE).color(colors(ui).done));
                    figure.union(ui.label(theme::muted(ui, "done on the checklist"))).explained(&hints::telemetry::LEGEND_GAINED);
                });
            }
            for (_, color, words, about) in others.into_iter().filter(|(is_there, ..)| return *is_there)
            {
                legend(ui, color, words, about);
            }
        });
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        bars(ui, area, runs, brought);
    });
}

/// A figure is raised so many times at the most.
const MOST_RAISED: usize = 6;

/// Where it is kept whether figures stand over the bars, for the words above them.
fn figures_id() -> egui::Id
{
    return egui::Id::new("run_chart_figures");
}

/// What stands over a bar: how much was done, or how long it was.
struct Figure
{
    bar: Rect,
    words: String,
    ink: Color32,
}

/// Write the figures that have room beside the bars and the other figures. Returns whether
/// one of them tells what was done.
fn write_figures(ui: &egui::Ui, top: f32, bars: &[Rect], figures: Vec<Figure>) -> bool
{
    let done = colors(ui).done;
    let mut written: Vec<Rect> = Vec::new();
    let mut is_done_told = false;
    for figure in figures
    {
        let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
        let words = ui.painter().layout_no_wrap(figure.words, font, figure.ink);
        let at = |bottom: f32| return Align2::CENTER_BOTTOM.anchor_size(pos2(figure.bar.center().x, bottom), words.size());
        let others = || return bars.iter().filter(|bar| return **bar != figure.bar).chain(&written);
        // Above whatever stands in its way, one after the other.
        let mut place = at(figure.bar.top() - 3.0);
        for _ in 0..MOST_RAISED
        {
            let core = place.shrink2(vec2(0.0, 2.0));
            match others().filter(|other| return other.intersects(core)).map(|other| return other.top()).reduce(f32::min)
            {
                Some(above) => place = at(above - 1.0),
                None => break,
            }
        }
        let core = place.shrink2(vec2(0.0, 2.0));
        if place.top() < top || others().any(|other| return other.intersects(core))
        {
            continue;
        }
        if figure.bar.top() - place.bottom() > 6.0
        {
            // It says whose figure this is.
            ui.painter().vline(figure.bar.center().x, (place.bottom() - 1.0)..=(figure.bar.top() - 1.0), Stroke::new(1.0_f32, figure.ink.gamma_multiply(0.55)));
        }
        is_done_told |= figure.ink == done;
        ui.painter().galley(place.min, words, figure.ink);
        written.push(place.expand2(vec2(3.0, 0.0)));
    }
    return is_done_told;
}

fn legend(ui: &mut egui::Ui, color: Color32, words: &str, about: &Hint)
{
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (spot, mark) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(spot, 2.5, color);
        let told = ui.label(theme::muted(ui, words));
        mark.union(told).explained(about);
    });
}

/// The room before a bar: runs of one day stand together, and a long pause is seen.
fn gap_before(before: Option<&PlayedRun>, run: &PlayedRun) -> f32
{
    let Some(before) = before else
    {
        return 0.0;
    };
    return match days_between(before, run)
    {
        days if days >= PAUSE_DAYS => PAUSE_GAP,
        _ if day_of(before.created_unix) != day_of(run.created_unix) => DAY_GAP,
        _ => 0.0,
    };
}

fn days_between(before: &PlayedRun, run: &PlayedRun) -> u64
{
    return run.created_unix.saturating_sub(before.created_unix) / DAY;
}

/// The newest runs that have room side by side, and the gap before each of them.
fn that_fit(runs: &[PlayedRun], width: f32) -> (&[PlayedRun], Vec<f32>)
{
    let mut room = width;
    let mut gaps = Vec::new();
    for (index, run) in runs.iter().enumerate().rev()
    {
        room -= LEAST_STEP;
        if room < 0.0 && !gaps.is_empty()
        {
            break;
        }
        let gap = gap_before(index.checked_sub(1).and_then(|before| return runs.get(before)), run);
        room -= gap;
        gaps.push(gap);
    }
    // Nothing is before the first one that is shown.
    if let Some(first) = gaps.last_mut()
    {
        *first = 0.0;
    }
    gaps.reverse();
    let shown = runs.get(runs.len().saturating_sub(gaps.len())..).unwrap_or(runs);
    return (shown, gaps);
}

/// Two strokes across the line on which the bars stand: here is time left out.
fn pause_mark(ui: &mut egui::Ui, ground: Rect, right: f32, (days, index): (u64, usize))
{
    let place = Rect::from_x_y_ranges((right - PAUSE_GAP)..=right, ground.y_range());
    let middle = place.center().x;
    let color = theme::colors(ui).faint;
    for aside in [-2.5, 2.5]
    {
        let ends = [pos2(middle + aside - 2.5, ground.bottom() + 5.0), pos2(middle + aside + 2.5, ground.bottom() - 5.0)];
        ui.painter().line_segment(ends, Stroke::new(1.5_f32, color));
    }
    let name = format!("{days} days without a run");
    ui.interact(place, ui.id().with(("run_pause", index)), Sense::hover()).explained(hints::telemetry::CHART_PAUSE.named(name));
}

fn bars(ui: &mut egui::Ui, area: Rect, runs: &[PlayedRun], brought: &BTreeMap<u64, SessionProgress>)
{
    let ground = Rect::from_min_max(pos2(area.left() + AXIS_WIDTH, area.top()), pos2(area.right(), area.bottom() - DAYS_HEIGHT));
    let (shown, gaps) = that_fit(runs, ground.width() - 4.0);
    let longest = top_of(shown);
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
            painter.text(pos2(ground.left() - 8.0, height), Align2::RIGHT_CENTER, words, font.clone(), colors.muted);
        }
    }
    let lengths = Rect::from_x_y_ranges(area.left()..=(ground.left() - 1.0), ground.y_range());
    ui.interact(lengths, ui.id().with("run_chart_lengths"), Sense::hover()).explained(&hints::telemetry::CHART_LENGTHS);
    let days = Rect::from_x_y_ranges(ground.x_range(), (ground.bottom() + 1.0)..=area.bottom());
    ui.interact(days, ui.id().with("run_chart_days"), Sense::hover()).explained(&hints::telemetry::CHART_DAYS);
    // cast: allow the number of runs is far below what an f32 counts
    let step = ((ground.width() - 4.0 - gaps.iter().sum::<f32>()) / shown.len().max(1) as f32).clamp(LEAST_STEP, MOST_STEP);
    let half = (step * BAR_SHARE).min(MOST_BAR) / 2.0;
    let mut day_before = String::new();
    let mut axis = AxisDays::from_today();
    let mut days_end = f32::NEG_INFINITY;
    let mut left = ground.left() + 4.0;
    let mut before: Option<&PlayedRun> = None;
    let (mut places, mut figures) = (Vec::with_capacity(shown.len()), Vec::new());
    for (index, (run, gap)) in shown.iter().zip(&gaps).enumerate()
    {
        left += gap;
        if let Some(days) = before.map(|before| return days_between(before, run)).filter(|days| return *days >= PAUSE_DAYS)
        {
            pause_mark(ui, ground, left, (days, index));
        }
        before = Some(run);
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
        let is_cut = seconds_of(run) > longest;
        let height = height_of(seconds_of(run).min(longest)).max(LEAST_BAR);
        let bar = Rect::from_min_max(pos2(middle - half, ground.bottom() - height), pos2(middle + half, ground.bottom()));
        // Rounded at the top only: a bar stands on the line.
        let corner = CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 };
        painter.rect_filled(bar, corner, theme::mixed(color, colors.text, 0.25 * near));
        let session = brought.get(&run.created_unix);
        let mut figure = session.and_then(gained_in_figures).map(|gained| return (gained, colors.done));
        if is_cut
        {
            // A break across the bar, and its length over it, which the lines do not tell.
            let (at, slant) = (bar.top() + BREAK_AT, half * 0.35);
            let corners = [(-half, slant), (half, -slant), (half, BREAK_WIDTH - slant), (-half, BREAK_WIDTH + slant)];
            let corners = corners.map(|(across, down)| return pos2(middle + across, at + down)).to_vec();
            painter.add(egui::Shape::convex_polygon(corners, colors.surface, Stroke::NONE));
            figure = Some((lasting(u64::from(seconds_of(run))), colors.text));
        }
        places.push(bar);
        figures.extend(figure.map(|(words, ink)| return Figure { bar, words, ink }));
        response.explained_by(|ui| {
            ui.set_max_width(HINT_WIDTH);
            ui.label(theme::strong(ui, run.told.as_str(), theme::BODY_SIZE));
            if let Some(so_far) = run.lasted.filter(|_| return run.is_now)
            {
                ui.label(format!("{} so far", lasting(so_far)));
            }
            ui.label(theme::muted(ui, run.profile.as_str()));
            ui.label(theme::muted(ui, local_datetime(run.created_unix)));
            if let Some(session) = session
            {
                ui.separator();
                session_hint(ui, session);
            }
            hint_below(ui, &hints::telemetry::RUN_BAR);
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
    let is_done_told = write_figures(ui, area.top(), &places, figures);
    if ui.data(|data| return data.get_temp(figures_id())) != Some(is_done_told)
    {
        ui.data_mut(|data| data.insert_temp(figures_id(), is_done_told));
        ui.ctx().request_repaint();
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
    fn runs_of_one_day_stand_together_and_a_long_pause_is_seen()
    {
        let at = |days: u64, minutes: u64| {
            let created_unix = 1_790_000_000 + days * DAY + minutes * 60;
            return PlayedRun { created_unix, ..run(Some(60), false) };
        };
        let runs = [at(0, 0), at(0, 5), at(1, 0), at(20, 0)];
        let (shown, gaps) = that_fit(&runs, 400.0);
        assert_eq!(shown.len(), 4);
        assert_eq!(gaps, [0.0, 0.0, DAY_GAP, PAUSE_GAP]);
        // The oldest make room for the newest, and all that is shown stays inside.
        let (shown, gaps) = that_fit(&runs, PAUSE_GAP + 2.0 * LEAST_STEP + 1.0);
        assert_eq!(shown.first().map(|run| return run.created_unix), Some(at(1, 0).created_unix));
        assert_eq!(gaps, [0.0, PAUSE_GAP]);
        assert_eq!(that_fit(&runs, 1.0).0.len(), 1, "one is always shown");
        assert!(that_fit(&[], 100.0).0.is_empty());
    }

    #[test]
    fn a_single_run_that_is_far_longer_does_not_flatten_the_others()
    {
        let runs = |lengths: &[u64]| return lengths.iter().map(|length| return run(Some(*length), false)).collect::<Vec<_>>();
        assert_eq!(top_of(&runs(&[600, 32_880, 7680, 60])), 9600, "the night it was left running");
        assert_eq!(top_of(&runs(&[600, 9000, 7680])), 9000);
        assert_eq!(top_of(&runs(&[600])), 600, "it is the only one");
        assert_eq!(top_of(&[]), 1);
    }

    #[test]
    fn runs_without_a_length_are_drawn_and_counted_out()
    {
        assert_eq!(how_long(&[run(None, false)]), None, "nothing is known of how long");
        assert_eq!(how_long(&[run(Some(3480), false)]).as_deref(), Some("58 min"));
        let runs = [run(Some(7), true), run(None, false), run(Some(32_880), false), run(Some(3480), false)];
        assert_eq!(how_long(&runs).as_deref(), Some("Usually 58 min, 9 h 8 min at the longest"));
        assert_eq!(whole_time(&runs), 36_367);
        let context = egui::Context::default();
        let drawn = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| run_chart(ui, "Runs", 0.0, &runs, &BTreeMap::new()));
        });
        assert!(!drawn.shapes.is_empty());
    }
}
