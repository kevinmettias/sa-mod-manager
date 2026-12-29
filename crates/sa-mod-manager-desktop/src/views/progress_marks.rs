//! How far something is: a ring with its figure in it, a bar, and a tile with
//! the sign of what it is about.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::motion::{GROWING, gliding};
use super::super::theme::{self, colors};
use super::icons::arc;

/// A bar is this high where it stands by itself.
pub(super) const BAR_HEIGHT: f32 = 6.0;

/// The top of a circle, in turns from its right.
const TOP: f32 = -0.25;

/// A ring that is closed at 1.
pub(super) fn paint_ring(painter: &egui::Painter, center: Pos2, radius: f32, width: f32, share: f32, [color, ground]: [Color32; 2])
{
    painter.circle_stroke(center, radius, Stroke::new(width, ground));
    let share = share.clamp(0.0, 1.0);
    if share <= 0.0
    {
        return;
    }
    if share >= 1.0
    {
        painter.circle_stroke(center, radius, Stroke::new(width, color));
        return;
    }
    let points = arc(center, radius, TOP, TOP + share);
    for end in [points.first(), points.last()].into_iter().flatten()
    {
        painter.circle_filled(*end, width / 2.0, color);
    }
    painter.add(Shape::line(points, Stroke::new(width, color)));
}

/// How thick the line of a ring is that is so wide.
pub(super) fn ring_line(side: f32) -> f32
{
    return (side * 0.075).max(3.0);
}

/// A ring of `side` with a figure and a word under it.
pub(super) fn figure_ring(ui: &mut egui::Ui, side: f32, share: f32, figure: &str, word: &str) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, format!("{word}: {figure}")));
    let colors = colors(ui);
    let width = ring_line(side);
    let share = gliding(ui.ctx(), response.id.with("share"), share, GROWING);
    paint_ring(ui.painter(), cell.center(), side / 2.0 - width, width, share, [colors.done, colors.line]);
    let figure = ui.painter().layout_no_wrap(figure.to_string(), theme::strong_font(ui.style(), side * 0.2), colors.text);
    let word = ui.painter().layout_no_wrap(word.to_string(), egui::FontId::proportional(theme::SMALL_SIZE), colors.muted);
    let height = figure.size().y + word.size().y;
    let top = cell.center().y - height / 2.0;
    let figure_height = figure.size().y;
    ui.painter().galley(pos2(cell.center().x - figure.size().x / 2.0, top), figure, colors.text);
    ui.painter().galley(pos2(cell.center().x - word.size().x / 2.0, top + figure_height), word, colors.muted);
    return response;
}

/// Fill `area` as a bar that is full at 1.
pub(super) fn paint_bar(painter: &egui::Painter, area: Rect, share: f32, [color, ground]: [Color32; 2])
{
    let corner = CornerRadius::same(rounding(area.height()));
    painter.rect_filled(area, corner, ground);
    let share = share.clamp(0.0, 1.0);
    if share > 0.0
    {
        // What has begun is seen, however little it is.
        let filled = (area.width() * share).max(area.height());
        painter.rect_filled(Rect::from_min_size(area.min, vec2(filled, area.height())), corner, color);
    }
}

/// Half a height as the corner of a bar.
fn rounding(height: f32) -> u8
{
    // cast: allow the height of a bar is a few points
    return (height / 2.0).clamp(0.0, 32.0) as u8;
}

/// A bar in a line of text.
pub(super) fn progress_bar(ui: &mut egui::Ui, width: f32, share: f32) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(vec2(width, BAR_HEIGHT), egui::Sense::hover());
    let colors = colors(ui);
    paint_bar(ui.painter(), cell, share, [colors.done, colors.line]);
    return response;
}

/// The share `part` is of `whole`, for a ring or a bar.
pub(super) fn share_of(part: usize, whole: usize) -> f32
{
    let (Ok(part), Ok(whole)) = (u16::try_from(part), u16::try_from(whole)) else
    {
        return 0.0;
    };
    return if whole == 0 { 0.0 } else { f32::from(part) / f32::from(whole) };
}

/// A rounded tile in the colour of what it stands for.
pub(super) fn paint_tile(painter: &egui::Painter, area: Rect, color: Color32)
{
    painter.rect_filled(area, CornerRadius::same(rounding(area.height() * 0.5)), color);
}

/// What is drawn on a coloured ground.
pub(super) const INK: Color32 = Color32::from_rgb(16, 20, 27);

/// One character with the middle of what is drawn of it at `center`.
pub(super) fn paint_sign(painter: &egui::Painter, center: Pos2, size: f32, color: Color32, sign: &str)
{
    let galley = painter.layout_no_wrap(sign.to_string(), egui::FontId::proportional(size), color);
    // The mesh bounds are those of the drawn character, which a line of text
    // does not center.
    let drawn = galley.mesh_bounds.center();
    painter.galley(pos2(center.x - drawn.x, center.y - drawn.y), galley, color);
}

/// A percentage without decimals. What is begun is never 0%, and what is not
/// finished never 100%.
pub(super) fn whole_percent(percent: f64) -> String
{
    if percent > 0.0 && percent < 1.0
    {
        return "<1%".to_string();
    }
    return format!("{:.0}%", if percent < 100.0 { percent.min(99.0) } else { percent });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_whole_percentage_tells_begun_from_not_begun_and_nearly_from_done()
    {
        let words = [0.0, 0.5, 1.0, 37.9, 99.6, 100.0].map(whole_percent);
        assert_eq!(words, ["0%", "<1%", "1%", "38%", "99%", "100%"]);
    }

    #[test]
    fn a_share_of_nothing_is_empty()
    {
        assert_eq!(share_of(3, 0).total_cmp(&0.0), std::cmp::Ordering::Equal);
        assert_eq!(share_of(1, 4).total_cmp(&0.25), std::cmp::Ordering::Equal);
    }
}
