//! Every crash of the game by the place it happened at, each on its line of the days: one
//! that comes back is told at a glance from one that was only once.

use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, Vec2, pos2, vec2};
use super::super::super::window::ManagerWindow;
use super::super::crash_words::{crash_line, crash_meaning, crash_place, files_left, how_often, open_left_file};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::mod_tile::cut;
use super::super::moments::{AxisDays, ago, day_named, day_of};
use super::super::page_parts::{LongList, counted, titled_card};
use crate::prelude::unix_now;
use crate::theme::{self, colors};
use crate::workspace::KnownCrash;

const LINE_HEIGHT: f32 = 46.0;
const DAYS_HEIGHT: f32 = 20.0;
/// How many places are shown before somebody asks for all of them.
const FIRST_PLACES: usize = 6;

/// The part of the width that the words take, and the least that the days get. Below that
/// they are left out.
const WORDS_SHARE: f32 = 0.36;
const LEAST_LANE: f32 = 260.0;
/// What stands at the end of a line: how often, and the last time.
const END_WIDTH: f32 = 132.0;
/// The part of that which the button for the files takes.
const FILES_WIDTH: f32 = 30.0;
const SIGN_ROOM: f32 = 30.0;

const DOT: f32 = 5.0;
/// The least from one label of the days to the next.
const DAY_STEP: f32 = 92.0;
const DAY: u64 = 24 * 60 * 60;

/// The days that the lines are of, on their place in the picture.
struct Days
{
    from: u64,
    to: u64,
    left: f32,
    right: f32,
}

impl Days
{
    /// From a day before the oldest crash until now.
    fn of(crashes: &[KnownCrash], now: u64, [left, right]: [f32; 2]) -> Self
    {
        let oldest = crashes.iter().map(|known| return known.crash.at_unix).min().unwrap_or(now);
        return Self { from: oldest.saturating_sub(DAY), to: now.max(oldest.saturating_add(DAY)), left, right };
    }

    fn at(&self, unix: u64) -> f32
    {
        let span = self.to.saturating_sub(self.from).max(1);
        let passed = unix.clamp(self.from, self.to).saturating_sub(self.from);
        // cast: allow some months in seconds, for a place on the screen
        return egui::lerp(self.left..=self.right, passed as f32 / span as f32);
    }

    /// The moments that get a label, some days apart.
    fn labels(&self) -> Vec<u64>
    {
        // cast: allow a screen has room for a few dozen labels at the most
        let fitting = ((self.right - self.left) / DAY_STEP).max(1.0) as u64;
        let days = self.to.saturating_sub(self.from).div_ceil(DAY).max(1);
        let step = days.div_ceil(fitting).max(1).saturating_mul(DAY);
        return (0..=fitting).map(|count| return self.to.saturating_sub(step.saturating_mul(count))).take_while(|unix| return *unix >= self.from).collect();
    }
}

/// The labels below the lines, and at `ground` a fine line for each, below the dots.
fn paint_days(ui: &egui::Ui, days: &Days, area: Rect, ground: egui::layers::ShapeIdx)
{
    let colors = colors(ui);
    let font = FontId::proportional(theme::TINY_SIZE);
    let axis = AxisDays::from_today();
    let bottom = area.bottom() - DAYS_HEIGHT;
    let mut lines = Vec::new();
    for (index, unix) in days.labels().into_iter().enumerate()
    {
        let place = days.at(unix);
        let line = Stroke::new(1.0_f32, theme::mixed(colors.surface, colors.line, 0.7));
        lines.push(egui::Shape::line_segment([pos2(place, area.top()), pos2(place, bottom)], line));
        let (words, side) = if index == 0 { ("Today".to_string(), Align2::RIGHT_BOTTOM) } else { (axis.label(&day_of(unix)), Align2::CENTER_BOTTOM) };
        ui.painter().text(pos2(if index == 0 { place + DOT } else { place }, area.bottom()), side, words, font.clone(), colors.muted);
    }
    ui.painter().set(ground, lines);
}

/// The dots of the crashes at one place, each with its time.
fn paint_lane(ui: &egui::Ui, days: &Days, middle: f32, there: &[&KnownCrash], [ink, ground]: [Color32; 2])
{
    let colors = colors(ui);
    ui.painter().hline(days.left..=days.right, middle, Stroke::new(1.0_f32, colors.line));
    if let [newest, .., oldest] = there
    {
        let span = days.at(oldest.crash.at_unix)..=days.at(newest.crash.at_unix);
        ui.painter().hline(span, middle, Stroke::new(3.0_f32, theme::mixed(colors.surface, ink, 0.45)));
    }
    // The newest stands at its time, and those of the same hours beside it, so that each is
    // seen. It is drawn last and lies on top.
    let mut places: Vec<f32> = Vec::new();
    for known in there
    {
        let room = places.last().map_or(f32::INFINITY, |after| return after - DOT * 1.7);
        places.push(days.at(known.crash.at_unix).min(room));
    }
    for (known, place) in there.iter().zip(places).rev()
    {
        let dot = pos2(place, middle);
        let id = ui.id().with(("crash", known.crash.at_unix, known.crash.pid));
        let response = ui.interact(Rect::from_center_size(dot, Vec2::splat(DOT * 3.0)), id, Sense::hover());
        let size = if response.hovered() { DOT * 1.4 } else { DOT };
        ui.painter().circle(dot, size, ink, Stroke::new(1.5_f32, ground));
        response.explained(hints::telemetry::CRASH_DOT.about(crash_line(known)));
    }
}

impl ManagerWindow
{
    /// Nothing for a game that never crashed.
    pub(super) fn crash_places_card(&mut self, ui: &mut egui::Ui)
    {
        let history = self.crash_watch.shown();
        let Some(oldest) = history.crashes.last() else
        {
            return;
        };
        let places = history.by_place();
        let title = format!(
            "{} at {} since {}",
            counted(history.crashes.len(), "crash", "crashes"),
            counted(places.len(), "place", "places"),
            day_named(oldest.crash.at_unix)
        );
        titled_card(ui, Icon::Warning, hints::telemetry::CRASH_PLACES.named(title.as_str()), |ui| {
            ui.label(theme::muted(ui, "From what Windows keeps of them, also when the game was not started here. Dots on one line are the same crash again."));
            ui.spacing_mut().item_spacing.y = 0.0;
            let list = LongList::new(ui, "crash-places", [places.len(), FIRST_PLACES]);
            let shown = list.shown(ui);
            let width = ui.available_width();
            let words = SIGN_ROOM + (width * WORDS_SHARE).min(460.0);
            let has_lanes = width - words - END_WIDTH >= LEAST_LANE;
            let left = ui.cursor().left();
            let days = Days::of(&history.crashes, unix_now(), [left + words + DOT * 2.0, left + width - END_WIDTH - DOT * 2.0]);
            let ground = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            for there in places.iter().take(shown)
            {
                self.crash_place_line(ui, there, has_lanes.then_some(&days), words);
            }
            if has_lanes
            {
                let (axis, below) = ui.allocate_exact_size(vec2(width, DAYS_HEIGHT), Sense::hover());
                below.explained(&hints::telemetry::CRASH_DAYS);
                paint_days(ui, &days, Rect::from_min_max(pos2(left, top), axis.max), ground);
            }
            ui.spacing_mut().item_spacing.y = 6.0;
            list.more_button(ui);
        });
    }

    /// One place: whose file it is in, when it crashed there, and how often.
    fn crash_place_line(&mut self, ui: &mut egui::Ui, there: &[&KnownCrash], days: Option<&Days>, words: f32)
    {
        let Some(newest) = there.first() else
        {
            return;
        };
        let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::hover());
        let colors = colors(ui);
        // What happened once may never happen again.
        let ink = if there.len() > 1 { colors.danger } else { colors.warning };
        let place = crash_place(newest, |id| return self.title_of_mod(id));
        let title = first_large(&place);
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{title}: {}", there.len())));
        Icon::Warning.paint(ui.painter(), pos2(line.left() + 9.0, line.center().y), 16.0, ink);
        let from = line.left() + SIGN_ROOM;
        let room = if days.is_some() { words - SIGN_ROOM - DOT * 3.0 } else { line.width() - SIGN_ROOM - END_WIDTH };
        let named = cut(ui, &title, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, room);
        let whole = format!("{}  \u{b7}  {}", newest.crash.place(), newest.crash.exception());
        let exact = cut(ui, &whole, FontId::proportional(theme::SMALL_SIZE), colors.muted, room);
        let height = named.size().y + exact.size().y;
        let at = line.center().y - height / 2.0;
        let below = at + named.size().y;
        // The sign belongs to the words.
        let words_area = Rect::from_min_max(pos2(line.left(), at), pos2(from + room, at + height));
        ui.painter().galley(pos2(from, at), named, colors.text);
        ui.painter().galley(pos2(from, below), exact, colors.muted);
        let about = hints::telemetry::CRASH_PLACE.named(title.as_str()).about(format!("{whole}\n{}", crash_meaning(newest)));
        ui.interact(words_area, response.id.with("words"), Sense::hover()).explained(about);
        if let Some(days) = days
        {
            paint_lane(ui, days, line.center().y, there, [ink, colors.surface]);
        }
        let end = Rect::from_min_max(pos2(line.right() - END_WIDTH + 12.0, line.top()), line.max);
        let often = if there.len() == 1 { "once".to_string() } else { format!("{} times", there.len()) };
        ui.painter().text(pos2(end.left(), line.center().y - 1.0), Align2::LEFT_BOTTOM, often, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text);
        let last = ago(newest.crash.at_unix);
        ui.painter().text(pos2(end.left(), line.center().y + 1.0), Align2::LEFT_TOP, last, FontId::proportional(theme::SMALL_SIZE), colors.muted);
        let often_area = end.with_max_x(line.right() - FILES_WIDTH);
        ui.interact(often_area, response.id.with("count"), Sense::hover()).explained(hints::telemetry::CRASH_COUNT.about(how_often(there)));
        // The newest crash that left something behind is the one to look at.
        let left_files = there.iter().map(|known| return files_left(&known.crash.files)).find(|files| return !files.is_empty());
        if let Some(files) = left_files
        {
            let spot = Rect::from_center_size(pos2(line.right() - 14.0, line.center().y), Vec2::splat(26.0));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(spot).id_salt(response.id.with("files")));
            let button = icon_button(&mut inside, Icon::File, &hints::telemetry::CRASH_FILES);
            button.context_menu(|ui| {
                for (hint, path) in &files
                {
                    if ui.button(hint.name).explained(hint.about(path.display().to_string())).clicked()
                    {
                        open_left_file(path);
                        ui.close_menu();
                    }
                }
            });
            if button.clicked() && let Some((_, path)) = files.first()
            {
                open_left_file(path);
            }
        }
    }
}

/// The words with a capital at the start.
fn first_large(words: &str) -> String
{
    let mut letters = words.chars();
    return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::game_launch::CrashedIn;
    use crate::window::crash_watch::tests::crash_in;

    const NOON: u64 = 1_790_000_000;

    #[test]
    fn the_days_go_from_before_the_first_crash_until_today()
    {
        let crashes = [crash_in(CrashedIn::NoFile, "unknown", NOON), crash_in(CrashedIn::NoFile, "unknown", NOON - DAY * 9)];
        let days = Days::of(&crashes, NOON + DAY, [100.0, 1200.0]);
        assert!(days.at(NOON - DAY * 9) > 100.0, "the first crash does not stand at the edge");
        assert!((days.at(NOON + DAY) - 1200.0).abs() < 0.5);
        let labels = days.labels();
        assert_eq!(labels.first(), Some(&(NOON + DAY)));
        assert!(labels.iter().all(|unix| return *unix >= days.from) && labels.len() > 3, "{labels:?}");
        let places: Vec<f32> = labels.iter().map(|unix| return days.at(*unix)).collect();
        assert!(places.iter().zip(places.iter().skip(1)).all(|(later, earlier)| return later - earlier >= DAY_STEP * 0.9), "{places:?}");
    }

    #[test]
    fn one_crash_of_today_has_its_days_too()
    {
        let days = Days::of(&[crash_in(CrashedIn::NoFile, "unknown", NOON)], NOON + 60, [0.0, 300.0]);
        assert!(!days.labels().is_empty());
        assert!(days.at(NOON) < 300.0);
    }
}
