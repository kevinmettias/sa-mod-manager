//! The outline of a page while what belongs on it is still being read: pale blocks
//! where the words, the bars and the cards are going to be, and one sheen that wanders
//! over all of them. The page then comes out of the ground, where it used to jump in.

use eframe::egui::emath::GuiRounding;
use eframe::egui::{self, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use super::progress_marks::ring_line;
use crate::theme::{self, Colors, colors};

/// A page that is read sooner has no outline: something that only flashes up says nothing.
const PATIENCE: f64 = 0.07;

/// How long the outline takes to come out, and the page after it, in seconds.
const COMING: f32 = 0.2;

/// After so many seconds without it, an outline begins anew.
const FORGOTTEN: f64 = 0.5;

/// How long the sheen takes over the window, and how far to each side it is seen.
const SHEEN_SECONDS: f64 = 1.9;
const SHEEN_REACH: f32 = 260.0;

/// Where the sheen stays for somebody who wants nothing to move.
const STILL: f32 = 0.5;

/// The colour of a block changes along it in steps of this many points.
const STEP: f32 = 26.0;

/// How much of the colour of the words a block has, and one that the sheen is on.
const PALE: f32 = 0.075;
const BRIGHT: f32 = 0.15;

/// When an outline was first drawn, and when for the last time.
#[derive(Clone, Copy)]
struct Seen
{
    since: f64,
    last: f64,
}

fn store(page: &str) -> egui::Id
{
    return egui::Id::new(("the-outline-of", page));
}

/// How far something is that began so many seconds ago: quick at first, then slower.
fn come_out(seconds: f64) -> f32
{
    // cast: allow a few seconds
    let left = 1.0 - (seconds as f32 / COMING).clamp(0.0, 1.0);
    return 1.0 - left * left;
}

pub(super) struct PageOutline
{
    painter: Painter,
    colors: &'static Colors,
    /// From nothing to 1 while it comes out.
    strength: f32,
    /// Where the sheen is, from the left edge of the window.
    sheen: f32,
}

impl PageOutline
{
    /// The outline of the page with this name in the area that is left of `ui`.
    pub(super) fn begin(ui: &egui::Ui, page: &str) -> Self
    {
        let is_still = ui.style().animation_time <= 0.0;
        let now = ui.input(|input| return input.time);
        let seen = ui.data_mut(|data| {
            let kept = data.get_temp::<Seen>(store(page)).filter(|seen| return now - seen.last < FORGOTTEN);
            let seen = Seen { since: kept.map_or(now, |seen| return seen.since), last: now };
            data.insert_temp(store(page), seen);
            return seen;
        });
        ui.ctx().request_repaint();
        let width = ui.ctx().screen_rect().width() + SHEEN_REACH * 2.0;
        // cast: allow a place in the window
        let way = if is_still { STILL } else { ((now - seen.since) / SHEEN_SECONDS).fract() as f32 };
        let sheen = way * width - SHEEN_REACH;
        return Self { painter: ui.painter().clone(), colors: colors(ui), strength: come_out(now - seen.since - PATIENCE), sheen };
    }

    /// The colour of a block at this place across the window.
    fn color_at(&self, across: f32) -> Color32
    {
        let near = (1.0 - (across - self.sheen).abs() / SHEEN_REACH).clamp(0.0, 1.0);
        // Soft at both ends, so that the sheen has no edge.
        let near = near * near * (3.0 - 2.0 * near);
        let color = theme::mixed(self.colors.surface, self.colors.text, PALE + (BRIGHT - PALE) * near);
        return color.gamma_multiply(self.strength);
    }

    /// Something that is going to stand here.
    pub(super) fn block(&self, area: Rect, corner: u8)
    {
        let area = area.round_to_pixels(self.painter.pixels_per_point());
        let round = f32::from(corner).min(area.height() / 2.0).min(area.width() / 2.0);
        let inner = area.shrink2(vec2(round, 0.0));
        // cast: allow a corner of a few points
        let corner = round as u8;
        let left = Rect::from_min_max(area.left_top(), inner.left_bottom());
        let right = Rect::from_min_max(inner.right_top(), area.right_bottom());
        self.painter.rect_filled(left, CornerRadius { nw: corner, sw: corner, ..CornerRadius::ZERO }, self.color_at(left.center().x));
        self.painter.rect_filled(right, CornerRadius { ne: corner, se: corner, ..CornerRadius::ZERO }, self.color_at(right.center().x));
        // cast: allow at most a few dozen steps
        let steps = (inner.width() / STEP).ceil().max(1.0) as u16;
        let mut mesh = Mesh::default();
        for step in 0..=steps
        {
            let across = egui::lerp(inner.x_range(), f32::from(step) / f32::from(steps));
            let first = u32::from(step).saturating_mul(2);
            mesh.colored_vertex(pos2(across, inner.top()), self.color_at(across));
            mesh.colored_vertex(pos2(across, inner.bottom()), self.color_at(across));
            if step < steps
            {
                let [below, next, last] = [1, 2, 3].map(|further| return first.saturating_add(further));
                mesh.add_triangle(first, below, next);
                mesh.add_triangle(below, last, next);
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// A line of words with its middle at this height, for letters of this size.
    pub(super) fn words(&self, left: Pos2, width: f32, size: f32)
    {
        self.block(Rect::from_min_size(pos2(left.x, left.y - size * 0.36), vec2(width, size * 0.72)), 4);
    }

    /// The ring with a figure in it that fills this square.
    pub(super) fn ring(&self, square: Rect)
    {
        let line = ring_line(square.width());
        // The line lies around the circle.
        self.painter.circle_stroke(square.center(), square.width() / 2.0 - line, Stroke::new(line, self.color_at(square.center().x)));
    }

    /// The ground of a card.
    pub(super) fn card(&self, area: Rect)
    {
        let [fill, line] = [self.colors.surface, self.colors.line].map(|color| return color.gamma_multiply(self.strength));
        self.painter.rect(area, CornerRadius::same(theme::CARD_CORNER), fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    }

    /// Ground that is filled later as a whole, such as with a map.
    pub(super) fn ground(&self, area: Rect, corner: u8)
    {
        self.painter.rect_filled(area, CornerRadius::same(corner), self.colors.sunken.gamma_multiply(self.strength));
    }

    /// What the page is waiting for, in the middle of an area, over a bar that runs.
    pub(super) fn told(&self, middle: Pos2, words: &str)
    {
        let ink = self.colors.muted.gamma_multiply(self.strength);
        self.painter.text(pos2(middle.x, middle.y - 12.0), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(theme::BODY_SIZE), ink);
        let bar = Rect::from_center_size(pos2(middle.x, middle.y + 10.0), Vec2::new(200.0, 4.0));
        self.painter.rect_filled(bar, CornerRadius::same(2), self.colors.line.gamma_multiply(self.strength));
        let screen = self.painter.ctx().screen_rect();
        let way = (self.sheen + SHEEN_REACH) / (screen.width() + SHEEN_REACH * 2.0);
        let length = bar.width() * 0.4;
        let from = bar.left() - length + (bar.width() + length) * way;
        let lit = Rect::from_min_size(pos2(from, bar.top()), vec2(length, bar.height())).intersect(bar);
        if lit.is_positive()
        {
            self.painter.rect_filled(lit, CornerRadius::same(2), self.colors.accent.gamma_multiply(self.strength));
        }
    }
}

/// Let the page come out where its outline was a moment ago, on an area with such corners
/// and out of ground of this colour. This goes last.
pub(super) fn come_out_of_outline(ui: &egui::Ui, page: &str, (area, corner): (Rect, u8), ground: Color32)
{
    let now = ui.input(|input| return input.time);
    let Some(seen) = ui.data(|data| return data.get_temp::<Seen>(store(page))) else
    {
        return;
    };
    let covered = if ui.style().animation_time > 0.0 { 1.0 - come_out(now - seen.last) } else { 0.0 };
    if covered <= 0.0
    {
        ui.data_mut(|data| data.remove::<Seen>(store(page)));
        return;
    }
    ui.painter().rect_filled(area, CornerRadius::same(corner), ground.gamma_multiply(covered));
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The shapes of one frame at this time, and what `draw` tells.
    fn at<Told>(context: &egui::Context, time: f64, draw: impl FnOnce(&mut egui::Ui) -> Told) -> (usize, Told)
    {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..egui::RawInput::default()
        };
        let mut draw = Some(draw);
        let mut told = None;
        let output = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                told = draw.take().map(|draw| return draw(ui));
            });
        });
        return (output.shapes.len(), told.expect("drawn once"));
    }

    fn strength(context: &egui::Context, time: f64) -> f32
    {
        return at(context, time, |ui| return PageOutline::begin(ui, "a page").strength).1;
    }

    #[test]
    fn an_outline_waits_a_moment_and_then_comes_out()
    {
        let context = egui::Context::default();
        let [first, early, half, full] = [1.0, 1.05, 1.15, 1.4].map(|time| return strength(&context, time));
        assert_eq!([first, early, full], [0.0, 0.0, 1.0]);
        assert!(half > 0.0 && half < 1.0, "{half}");
        assert!(strength(&context, 9.0) <= 0.0, "a page that is read again later begins anew");
    }

    #[test]
    fn the_page_comes_out_where_its_outline_was_and_only_then()
    {
        let context = egui::Context::default();
        let cover = |time: f64| return at(&context, time, |ui| come_out_of_outline(ui, "a page", (ui.max_rect(), 0), Color32::BLACK)).0;
        let bare = cover(1.0);
        strength(&context, 2.0);
        assert_eq!(cover(2.05), bare.saturating_add(1), "something lies over the page");
        assert_eq!(cover(2.5), bare);
        assert_eq!(cover(2.6), bare);
    }

    #[test]
    fn the_sheen_brightens_a_block_where_it_is()
    {
        let context = egui::Context::default();
        at(&context, 1.0, |ui| PageOutline::begin(ui, "a page"));
        let (_, [here, away]) = at(&context, 1.45, |ui| {
            let outline = PageOutline::begin(ui, "a page");
            return [outline.sheen, outline.sheen + SHEEN_REACH].map(|across| return outline.color_at(across));
        });
        let [here, away] = [here, away].map(|color| return u16::from(color.r()).saturating_add(u16::from(color.b())));
        let is_dark = context.style().visuals.dark_mode;
        assert!(if is_dark { here > away } else { here < away }, "{here} beside {away}");
    }
}
