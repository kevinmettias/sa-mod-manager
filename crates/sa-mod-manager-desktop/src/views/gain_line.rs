//! How far the whole game was and how far it is now, as one line: what was done before
//! keeps quiet, and what came grows on at its end when its card is new.

use eframe::egui::{self, CornerRadius, Rect, pos2, vec2};
use super::hint::Explained;
use super::hints;
use super::super::theme::{self, colors};

const HEIGHT: f32 = 6.0;
const ROW: f32 = 20.0;

/// Between the figures, and between them and the line.
const WORD_GAP: f32 = 5.0;
const FIGURES_GAP: f32 = 12.0;

/// Between what was there and what came, and the least of that which is still seen.
const CUT: f32 = 1.5;
const LEAST: f32 = 4.0;

/// How long the card stands before the line grows, and how long it grows, in seconds.
const WAITS: f64 = 0.2;
const GROWS: f64 = 0.8;

/// Draw it as wide as there is room, with so much left free at both sides. The game's own
/// figures stand after it, and alone where nothing was gained.
pub(super) fn gain_line(ui: &mut egui::Ui, [left, right]: [f32; 2], [before, after]: [&str; 2])
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::hover());
    let response = response.explained(hints::story::GAIN_LINE.now(format!("{before}% before, {after}% after.")));
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("From {before}% to {after}%")));
    let colors = colors(ui);
    let quiet = egui::FontId::proportional(theme::SMALL_SIZE);
    let figures = [
        (format!("{after}%"), theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.text),
        ("\u{2192}".to_string(), quiet.clone(), colors.faint),
        (format!("{before}%"), quiet, colors.muted),
    ];
    let figures = figures.map(|(words, font, ink)| return (ui.painter().layout_no_wrap(words, font, ink), ink));
    let gain = shares(before, after);
    let mut right = row.right() - right;
    if gain.is_none()
    {
        // Without a line before them they stand where it would begin.
        let wide: f32 = figures.iter().map(|(figure, _)| return figure.size().x + WORD_GAP).sum();
        right = right.min(row.left() + left + wide - WORD_GAP);
    }
    for (figure, ink) in figures
    {
        right -= figure.size().x;
        ui.painter().galley(pos2(right, row.center().y - figure.size().y / 2.0), figure, ink);
        right -= WORD_GAP;
    }
    let middle = row.center().y;
    let line = Rect::from_min_max(pos2(row.left() + left, middle - HEIGHT / 2.0), pos2(right + WORD_GAP - FIGURES_GAP, middle + HEIGHT / 2.0));
    let Some(gain) = gain.filter(|_| return line.width() > 4.0 * HEIGHT) else
    {
        return;
    };
    let [was, came] = parts(line, gain, grown(ui, [before, after]));
    // cast: allow half the height of the line is three points
    let round = (HEIGHT / 2.0) as u8;
    let painter = ui.painter();
    painter.rect_filled(line, CornerRadius::same(round), colors.line);
    let begins = |is_first: bool| return CornerRadius { nw: if is_first { round } else { 0 }, sw: if is_first { round } else { 0 }, ne: 0, se: 0 };
    if was.width() > 0.0
    {
        painter.rect_filled(was, begins(true), theme::mixed(colors.surface, colors.done, 0.5));
    }
    if came.width() > 0.0
    {
        painter.rect_filled(came, CornerRadius { ne: round, se: round, ..begins(was.width() <= 0.0) }, colors.done);
    }
}

/// The two percentages as shares of the whole, where it became more.
fn shares(before: &str, after: &str) -> Option<[f32; 2]>
{
    let share = |figure: &str| return figure.trim().parse::<f32>().ok().map(|percent| return (percent / 100.0).clamp(0.0, 1.0));
    return share(before).zip(share(after)).filter(|(before, after)| return after > before).map(|(before, after)| return [before, after]);
}

/// Where what was there and what came lie on the line, the latter `grown` so far.
fn parts(line: Rect, [before, after]: [f32; 2], grown: f32) -> [Rect; 2]
{
    let at = |share: f32| return line.left() + line.width() * share;
    // However little came, it is seen, and at the end of the game it stays on the line.
    let end = at(after).max(line.left() + LEAST);
    let start = at(before).min(end - LEAST);
    let piece = |from: f32, to: f32| return Rect::from_min_max(pos2(from, line.top()), pos2(to.max(from), line.bottom()));
    return [piece(line.left(), start - CUT), piece(start, start + (end - start) * grown)];
}

/// How much of the gain is drawn, from the moment its card came.
fn grown(ui: &egui::Ui, gain: [&str; 2]) -> f32
{
    if ui.style().animation_time <= 0.0
    {
        return 1.0;
    }
    let now = ui.input(|input| return input.time);
    let came = ui.data_mut(|data| return *data.get_temp_mut_or_insert_with(ui.id().with("gain_line").with(gain), || return now));
    let passed = ((now - came - WAITS) / GROWS).clamp(0.0, 1.0);
    if passed < 1.0
    {
        ui.ctx().request_repaint();
    }
    // cast: allow a share between nothing and all of it
    return (1.0 - (1.0 - passed).powi(3)) as f32;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn line() -> Rect
    {
        return Rect::from_min_size(pos2(40.0, 10.0), vec2(200.0, HEIGHT));
    }

    #[test]
    fn what_came_begins_where_the_rest_ended()
    {
        let gain = shares("25", "50.0").expect("two figures");
        let [was, came] = parts(line(), gain, 1.0);
        assert!((was.right() - (90.0 - CUT)).abs() < 0.01 && (came.left() - 90.0).abs() < 0.01, "{was:?} {came:?}");
        assert!((came.right() - 140.0).abs() < 0.01, "{came:?}");
        let [_, begun] = parts(line(), gain, 0.5);
        assert!((begun.width() - 25.0).abs() < 0.01, "{begun:?}");
    }

    #[test]
    fn little_is_seen_and_the_end_stays_on_the_line()
    {
        for [before, after] in [["19.20", "19.25"], ["99.9", "100"], ["0", "0.01"]]
        {
            let [was, came] = parts(line(), shares(before, after).expect("two figures"), 1.0);
            assert!(came.width() >= LEAST - 0.01, "{before} {after}: {came:?}");
            assert!(was.left() >= line().left() - 0.01 && came.right() <= line().right() + 0.01, "{before} {after}: {was:?} {came:?}");
        }
    }

    #[test]
    fn a_figure_that_fell_or_cannot_be_read_draws_no_line()
    {
        assert!(shares("20", "10").is_none());
        assert!(shares("20", "20").is_none());
        assert!(shares("some", "10").is_none());
    }

    #[test]
    fn it_grows_once_and_stands_still_without_animations()
    {
        let context = egui::Context::default();
        let at = |time: f64| {
            let mut share = 0.0;
            let input = egui::RawInput { time: Some(time), ..egui::RawInput::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| share = grown(ui, ["1", "2"]));
            });
            return share;
        };
        assert!(at(5.0) < 0.01);
        let half = at(5.0 + WAITS + GROWS / 2.0);
        assert!(half > 0.5 && half < 0.99, "{half}");
        assert!(at(5.0 + WAITS + GROWS) > 0.99);
        assert!(at(9.0) > 0.99, "it does not begin again");
        let other = egui::Context::default();
        other.all_styles_mut(|style| style.animation_time = 0.0);
        let mut share = 0.0;
        let _ = other.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| share = grown(ui, ["1", "2"]));
        });
        assert!(share > 0.99);
    }
}
