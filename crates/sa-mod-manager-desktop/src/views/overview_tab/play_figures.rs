//! How much the game was played, at the end of the first card: a bar for each of the
//! last days, and the figures below them.

use eframe::egui::{self, CornerRadius, Pos2, Rect, Vec2, pos2, vec2};
use super::super::super::window::PlayedRun;
use super::super::compact_text::as_sentence;
use super::super::completion_tab::TimeLeft;
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::moments::{day_before, day_named, day_of, lasting};
use crate::theme::{self, colors};

const DAYS: usize = 14;
const DAY: u64 = 24 * 60 * 60;

/// The room it takes, which the first card has beside its words when it is wide.
pub(super) const FIGURES_SIZE: Vec2 = vec2(312.0, 90.0);

const BARS_HEIGHT: f32 = 44.0;
/// Between two bars, and how low a day without playing is drawn.
const BAR_GAP: f32 = 4.0;
const EMPTY_DAY: f32 = 2.0;
/// A day with less than this does not fill the height, however little there was on the others.
const LEAST_TOP: u64 = 60 * 60;

/// One of the last days.
struct PlayedDay
{
    name: String,
    seconds: u64,
    times: usize,
}

impl PlayedDay
{
    /// `Yesterday: 2 h 5 min, 3 times`.
    fn in_words(&self) -> String
    {
        return match self.times
        {
            0 => format!("{}: not played", self.name),
            1 => format!("{}: {}", self.name, lasting(self.seconds)),
            times => format!("{}: {}, {times} times", self.name, lasting(self.seconds)),
        };
    }
}

pub(super) struct PlayFigures
{
    /// The oldest first, today last.
    days: Vec<PlayedDay>,
    /// In seconds, as far as it was recorded.
    in_all: u64,
    times: usize,
}

impl PlayFigures
{
    /// Nothing for a game that was never played.
    pub(super) fn of(runs: &[PlayedRun], now: u64) -> Option<Self>
    {
        if runs.is_empty()
        {
            return None;
        }
        let moments = std::iter::successors(Some(now), |unix| return Some(day_before(*unix)));
        let mut days: Vec<(String, PlayedDay)> = moments
            .take(DAYS)
            .map(|unix| return (day_of(unix), PlayedDay { name: day_named(unix), seconds: 0, times: 0 }))
            .collect();
        days.reverse();
        // The day of a moment takes a while to work out, and most runs are older.
        let oldest = now.saturating_sub(DAY.saturating_mul(16));
        for run in runs.iter().filter(|run| return run.created_unix >= oldest)
        {
            let of_run = day_of(run.created_unix);
            if let Some((_, day)) = days.iter_mut().find(|(day, _)| return *day == of_run)
            {
                day.seconds = day.seconds.saturating_add(run.lasted.unwrap_or(0));
                day.times = day.times.saturating_add(1);
            }
        }
        return Some(Self {
            days: days.into_iter().map(|(_, day)| return day).collect(),
            in_all: runs.iter().filter_map(|run| return run.lasted).fold(0, u64::saturating_add),
            times: runs.len(),
        });
    }

    fn lately(&self) -> u64
    {
        return self.days.iter().map(|day| return day.seconds).fold(0, u64::saturating_add);
    }

    /// `7 h 16 min in the last 14 days`, `23 h 48 min in all` and what is left, or where
    /// that is not known, how often it was played.
    fn figures(&self, left: Option<&TimeLeft>) -> [(String, &'static str); 3]
    {
        let lately = match self.lately()
        {
            0 => "Not played".to_string(),
            seconds => lasting(seconds),
        };
        let last = match left
        {
            Some(left) => (left.hours.clone(), "to 100%"),
            None if self.times == 1 => ("Once".to_string(), "played"),
            None => (self.times.to_string(), "times played"),
        };
        return [(lately, "in the last 14 days"), (lasting(self.in_all), "in all"), last];
    }

    /// Draw it in `area`. Returns whether it was clicked, all of it leads to one page.
    pub(super) fn show(&self, ui: &mut egui::Ui, area: Rect, left: Option<&TimeLeft>) -> bool
    {
        let figures = self.figures(left);
        let response = ui.interact(area, ui.id().with("play_figures"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            let told: Vec<String> = figures.iter().map(|(value, label)| return format!("{value} {label}")).collect();
            return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, told.join(", "));
        });
        let pointer = response.hover_pos();
        let bars = Rect::from_min_size(area.min, vec2(area.width(), BARS_HEIGHT));
        let pointed_day = self.bars(ui, bars, pointer);
        let ink = if response.hovered() || response.has_focus() { colors(ui).accent } else { colors(ui).text };
        // Each figure is as wide as its words, and the same gap lies between them all.
        let painter = ui.painter();
        let (large, small) = (theme::strong_font(ui.style(), theme::SUBTITLE_SIZE), egui::FontId::proportional(theme::TINY_SIZE));
        let width_of = |words: &str, font: &egui::FontId| return painter.layout_no_wrap(words.to_string(), font.clone(), ink).size().x;
        let widths = figures.each_ref().map(|(value, label)| return width_of(value, &large).max(width_of(label, &small)));
        let gap = ((area.width() - widths.iter().sum::<f32>()) / 2.0).max(8.0);
        let mut start = area.left();
        let mut ends = Vec::new();
        for ((value, label), width) in figures.into_iter().zip(widths)
        {
            let cell = Rect::from_min_max(pos2(start, bars.bottom() + 8.0), pos2(start + width, area.bottom()));
            start += width + gap;
            ends.push(start - gap / 2.0);
            let painter = ui.painter();
            painter.text(cell.left_top(), egui::Align2::LEFT_TOP, value, large.clone(), ink);
            painter.text(cell.left_bottom(), egui::Align2::LEFT_BOTTOM, label, small.clone(), colors(ui).muted);
        }
        let is_clicked = response.clicked();
        let mut near = response;
        let said = match (pointed_day, pointer.filter(|pointer| return pointer.y > bars.bottom()))
        {
            (Some((day, cell)), _) =>
            {
                // The hint stands below the day that it is about.
                near.rect = cell;
                hints::overview::PLAYED_DAY.now(as_sentence(&day.in_words()))
            }
            (None, Some(pointer)) => match ends.iter().position(|end| return pointer.x < *end)
            {
                Some(0) => Said::from(&hints::overview::PLAYED_LATELY),
                Some(1) => Said::from(&hints::overview::PLAYED_IN_ALL),
                _ => left.map_or(Said::from(&hints::overview::TIMES_PLAYED), TimeLeft::said),
            },
            (None, None) => Said::from(&hints::overview::PLAY_FIGURES),
        };
        near.explained(said);
        return is_clicked;
    }

    /// A bar for each day, today in full colour. Returns the day at the pointer, and where
    /// it stands.
    fn bars(&self, ui: &egui::Ui, area: Rect, pointer: Option<Pos2>) -> Option<(&PlayedDay, Rect)>
    {
        let longest = self.days.iter().map(|day| return day.seconds).max().unwrap_or(0).max(LEAST_TOP);
        // cast: allow there are only a few days
        let step = (area.width() + BAR_GAP) / self.days.len().max(1) as f32;
        let colors = colors(ui);
        let mut pointed = None;
        let mut start = area.left();
        for (index, day) in self.days.iter().enumerate()
        {
            let cell = Rect::from_min_size(pos2(start, area.top()), vec2(step - BAR_GAP, area.height()));
            start += step;
            let is_pointed = pointer.is_some_and(|pointer| return cell.expand2(vec2(BAR_GAP / 2.0, 0.0)).contains(pointer));
            if is_pointed
            {
                pointed = Some((day, cell));
            }
            let is_today = index.saturating_add(1) == self.days.len();
            let least = if day.times > 0 { EMPTY_DAY * 2.0 } else { EMPTY_DAY };
            // cast: allow the height of a bar needs no more than the digits that f32 keeps
            let height = (day.seconds as f32 / longest as f32 * area.height()).max(least);
            let ink = match (day.times, is_today || is_pointed)
            {
                (0, false) => colors.faint.gamma_multiply(0.45),
                (0, true) => colors.faint,
                (_, true) => colors.accent,
                (_, false) => colors.accent.gamma_multiply(0.55),
            };
            let bar = Rect::from_min_max(pos2(cell.left(), cell.bottom() - height), cell.max);
            ui.painter().rect_filled(bar, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, ink);
        }
        return pointed;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The middle of a day everywhere, some time in 2026.
    const NOW: u64 = 1_790_035_200;

    fn run(created_unix: u64, lasted: Option<u64>) -> PlayedRun
    {
        return PlayedRun { created_unix, profile: String::new(), lasted, has_failed: false, told: String::new(), is_now: false };
    }

    #[test]
    fn each_of_the_last_days_has_what_was_played_on_it()
    {
        let runs = [run(NOW - DAY * 40, Some(7200)), run(NOW - DAY, Some(600)), run(NOW - DAY + 60, Some(1200)), run(NOW, None)];
        let figures = PlayFigures::of(&runs, NOW).expect("it was played");
        assert_eq!(figures.days.len(), DAYS);
        let last: Vec<(u64, usize)> = figures.days.iter().rev().take(3).map(|day| return (day.seconds, day.times)).collect();
        assert_eq!(last, [(0, 1), (1800, 2), (0, 0)]);
        assert_eq!((figures.lately(), figures.in_all, figures.times), (1800, 9000, 4));
        assert_eq!(figures.figures(None).map(|(value, label)| return format!("{value} {label}")), ["30 min in the last 14 days", "2 h 30 min in all", "4 times played"]);
        assert!(PlayFigures::of(&[], NOW).is_none());
    }

    #[test]
    fn a_day_tells_how_long_and_how_often()
    {
        let told = |seconds: u64, times: usize| return PlayedDay { name: "Yesterday".to_string(), seconds, times }.in_words();
        assert_eq!(told(7500, 3), "Yesterday: 2 h 5 min, 3 times");
        assert_eq!(told(7500, 1), "Yesterday: 2 h 5 min");
        assert_eq!(told(0, 0), "Yesterday: not played");
    }
}
