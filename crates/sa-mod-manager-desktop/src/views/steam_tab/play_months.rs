//! How long the game was played in each month, from the sessions that are known.

use eframe::egui::{self, CornerRadius, FontId, Rect, Sense, Stroke, pos2, vec2};
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::Icon;
use super::super::moments::lasting;
use super::super::page_parts::titled_card;
use crate::theme::{self, colors};
use crate::workspace::steam_play::DayOfPlay;

const CHART_HEIGHT: f32 = 132.0;
const AXIS_WIDTH: f32 = 40.0;
const MONTHS_HEIGHT: f32 = 20.0;
/// The room over the longest bar.
const HEADROOM: f32 = 8.0;
const MOST_BAR: f32 = 24.0;
const LEAST_STEP: f32 = 12.0;
const MOST_STEP: f32 = 64.0;
const BAR_SHARE: f32 = 0.7;
/// A month with a few minutes is still to be seen.
const LEAST_BAR: f32 = 3.0;
const NAME_ROOM: f32 = 10.0;

const HOUR: u64 = 3600;
/// The hours that the lines can be apart, and how many lines there are at the most.
const STEPS: [u64; 9] = [1, 2, 5, 10, 20, 25, 50, 100, 200];
const MOST_LINES: u64 = 4;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Month
{
    year: i64,
    /// From 1 on.
    month: u32,
    seconds: u64,
    days: usize,
    unlocked: usize,
}

impl Month
{
    fn name(&self) -> &'static str
    {
        let index = usize::try_from(self.month.saturating_sub(1)).unwrap_or(0);
        return MONTHS.get(index).copied().unwrap_or("");
    }

    fn after(&self) -> Self
    {
        let (year, month) = if self.month >= 12 { (self.year.saturating_add(1), 1) } else { (self.year, self.month.saturating_add(1)) };
        return Self { year, month, ..Self::default() };
    }
}

/// Every month from the first with a session to the last, those without one too.
fn months(days: &[DayOfPlay]) -> Vec<Month>
{
    let mut months: Vec<Month> = Vec::new();
    for day in days
    {
        while let Some(last) = months.last().copied().filter(|last| return (last.year, last.month) < (day.year, day.month))
        {
            months.push(last.after());
        }
        if months.is_empty()
        {
            months.push(Month { year: day.year, month: day.month, ..Month::default() });
        }
        if let Some(month) = months.last_mut()
        {
            month.seconds = month.seconds.saturating_add(day.seconds);
            month.days = month.days.saturating_add(1);
            month.unlocked = month.unlocked.saturating_add(day.unlocked);
        }
    }
    return months;
}

fn hours_between_lines(longest: u64) -> u64
{
    let hours = longest.div_ceil(HOUR).max(1);
    return STEPS.into_iter().find(|step| return hours.div_ceil(*step) <= MOST_LINES).unwrap_or_else(|| return hours.div_ceil(MOST_LINES));
}

pub(super) fn play_card(ui: &mut egui::Ui, days: &[DayOfPlay])
{
    let months = months(days);
    let (Some(first), Some(last)) = (months.first(), months.last()) else
    {
        return;
    };
    titled_card(ui, Icon::Telemetry, &hints::steam::PLAY_MONTHS, |ui| {
        let whole = months.iter().fold(0_u64, |sum, month| return sum.saturating_add(month.seconds));
        let from = format!("{} {}", first.name(), first.year);
        let told = if months.len() == 1 { format!("{} in {from}", lasting(whole)) } else { format!("{} from {from} to {} {}", lasting(whole), last.name(), last.year) };
        ui.label(theme::muted(ui, told)).explained(&hints::steam::MONTHS_SUM);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), CHART_HEIGHT), Sense::hover());
        bars(ui, area, &months);
    });
}

fn bars(ui: &mut egui::Ui, area: Rect, months: &[Month])
{
    let ground = Rect::from_min_max(pos2(area.left() + AXIS_WIDTH, area.top()), pos2(area.right(), area.bottom() - MONTHS_HEIGHT));
    // cast: allow a window has room for some hundred months at the most
    let fitting = (ground.width() / LEAST_STEP).max(1.0) as usize;
    let shown = months.get(months.len().saturating_sub(fitting)..).unwrap_or(months);
    let longest = shown.iter().map(|month| return month.seconds).max().unwrap_or(0).max(HOUR);
    // cast: allow a length in seconds needs no more precision than f32
    let height_of = |seconds: u64| return (ground.height() - HEADROOM) * (seconds as f32 / longest as f32);
    let colors = colors(ui);
    let font = FontId::proportional(theme::TINY_SIZE);
    let painter = ui.painter().clone();
    let step = usize::try_from(hours_between_lines(longest)).unwrap_or(usize::MAX);
    for hours in (0..=longest / HOUR).step_by(step)
    {
        let height = ground.bottom() - height_of(hours.saturating_mul(HOUR));
        painter.hline(ground.x_range(), height, Stroke::new(1.0_f32, theme::mixed(colors.surface, colors.line, 0.8)));
        if hours > 0
        {
            painter.text(pos2(ground.left() - 8.0, height), egui::Align2::RIGHT_CENTER, format!("{hours} h"), font.clone(), colors.muted);
        }
    }
    let hours = Rect::from_x_y_ranges(area.left()..=(ground.left() - 1.0), ground.y_range());
    ui.interact(hours, ui.id().with("play_month_hours"), Sense::hover()).explained(&hints::steam::MONTHS_HOURS);
    let names = Rect::from_x_y_ranges(ground.x_range(), (ground.bottom() + 1.0)..=area.bottom());
    ui.interact(names, ui.id().with("play_month_names"), Sense::hover()).explained(&hints::steam::MONTHS_NAMES);
    // cast: allow as above
    let step = (ground.width() / shown.len().max(1) as f32).clamp(LEAST_STEP, MOST_STEP);
    let half = (step * BAR_SHARE).min(MOST_BAR) / 2.0;
    let mut names_end = f32::NEG_INFINITY;
    let mut left = ground.left();
    for (index, month) in shown.iter().enumerate()
    {
        let place = Rect::from_x_y_ranges(left..=(left + step), ground.y_range());
        left += step;
        let response = ui.interact(place, ui.id().with(("play_month", month.year, month.month)), Sense::hover());
        let near = ui.ctx().animate_bool(response.id, response.hovered());
        if near > 0.0
        {
            painter.rect_filled(place, 4.0, colors.hovered.gamma_multiply(near));
        }
        if month.seconds > 0
        {
            let height = height_of(month.seconds).max(LEAST_BAR);
            let bar = Rect::from_x_y_ranges((place.center().x - half)..=(place.center().x + half), (ground.bottom() - height)..=ground.bottom());
            // Rounded at the top only: a bar stands on the line.
            painter.rect_filled(bar, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, theme::mixed(colors.accent, colors.text, 0.25 * near));
        }
        response.explained(about_month(month));
        // The year stands at its first month.
        let name = if index == 0 || month.month == 1 { format!("{} {}", month.name(), month.year) } else { month.name().to_string() };
        let words = painter.layout_no_wrap(name, font.clone(), colors.muted);
        let start = place.center().x - half;
        if start > names_end + NAME_ROOM && start + words.size().x <= area.right()
        {
            names_end = start + words.size().x;
            painter.galley(pos2(start, ground.bottom() + 5.0), words, colors.muted);
        }
    }
}

/// The month by its name, with what is known of it.
fn about_month(month: &Month) -> Said<'static>
{
    let awards = match month.unlocked
    {
        0 => String::new(),
        1 => ", one achievement".to_string(),
        several => format!(", {several} achievements"),
    };
    let played = if month.seconds == 0
    {
        "Not played".to_string()
    }
    else
    {
        let days = if month.days == 1 { "one day".to_string() } else { format!("{} days", month.days) };
        format!("{} on {days}", lasting(month.seconds))
    };
    return Said::from(&hints::steam::MONTH).named(format!("{} {}", month.name(), month.year)).about(format!("{played}{awards}"));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn day(year: i64, month: u32, day: u32, seconds: u64) -> DayOfPlay
    {
        return DayOfPlay { year, month, day, seconds, times: 1, unlocked: 1 };
    }

    #[test]
    fn months_without_play_keep_their_place()
    {
        let months = months(&[day(2025, 11, 3, 600), day(2025, 11, 9, 60), day(2026, 2, 1, HOUR)]);
        let told: Vec<_> = months.iter().map(|month| return (month.year, month.name(), month.seconds, month.days)).collect();
        assert_eq!(told, [(2025, "Nov", 660, 2), (2025, "Dec", 0, 0), (2026, "Jan", 0, 0), (2026, "Feb", HOUR, 1)]);
        assert!(super::months(&[]).is_empty());
    }

    #[test]
    fn a_few_round_lines_reach_over_the_longest_month()
    {
        assert_eq!(hours_between_lines(90), 1);
        assert_eq!(hours_between_lines(31 * HOUR), 10);
        for longest in [1, HOUR, 37 * HOUR, 700 * HOUR, 5000 * HOUR]
        {
            assert!(longest.div_ceil(HOUR).div_ceil(hours_between_lines(longest)) <= MOST_LINES, "{longest}");
        }
    }
}
