//! The checklist page while the save is read: the figures at the left, and the cards of
//! the categories in as many columns as there are going to be.

use eframe::egui::{self, Margin, Rect, Vec2, pos2, vec2};
use super::{CARD_GAP, FIGURES_SHARE, FIGURES_WIDTH, PageShape};
use super::super::cards::{card, heading};
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_outline::PageOutline;
use super::super::super::theme;

/// The name that the outline of this page is kept by.
pub(super) const PAGE: &str = "completion";

/// The same for the card with what to do next, where it stands on another page.
pub(super) const NEXT_CARD: &str = "next up";

/// A line of that card with the room to the next, what stands above the first of them, and
/// how many there usually are.
const NEXT_LINE: f32 = 48.0;
const ABOVE_LINES: f32 = 26.0;
const USUAL_KINDS: usize = 6;

/// The cards of the categories: how high they are, and what is in them.
const CARD_HEIGHT: f32 = 78.0;
const LEAST_CARD: f32 = 260.0;
const TILE_SIDE: f32 = 36.0;
const NAMES: [f32; 5] = [0.52, 0.34, 0.45, 0.6, 0.4];

pub(super) fn checklist_outline(ui: &mut egui::Ui)
{
    if PageShape::of(ui.available_width()) != PageShape::Stacked
    {
        let frame = egui::Frame::new().inner_margin(Margin { left: 0, right: 14, top: 0, bottom: 0 });
        let side = egui::SidePanel::left("completion_figures").frame(frame).resizable(false).show_separator_line(false);
        side.exact_width(FIGURES_WIDTH.min(ui.available_width() * FIGURES_SHARE)).show_inside(ui, |ui| {
            let outline = PageOutline::begin(ui, PAGE);
            let (room, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            figures_outline(&outline, room);
        });
    }
    let outline = PageOutline::begin(ui, PAGE);
    let (room, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let outline = &outline;
    let row = |top: f32, height: f32, widths: &[f32]| {
        let mut left = room.left();
        for width in widths.iter().map(|width| return width.min(room.right() - 8.0 - left)).take_while(|width| return *width > 20.0).collect::<Vec<_>>()
        {
            outline.block(Rect::from_min_size(pos2(left, room.top() + top), vec2(width, height)), theme::CONTROL_CORNER);
            left += width + 10.0;
        }
    };
    row(0.0, 30.0, &[room.width() * 0.46, 150.0, 166.0]);
    row(37.0, 28.0, &[77.0, 112.0, 72.0, 72.0, 76.0, 106.0]);
    outline.words(pos2(room.left() + 2.0, room.top() + 95.0), 130.0, theme::SUBTITLE_SIZE);
    cards_outline(outline, room.with_min_y(room.top() + 117.0));
}

/// The cards of the categories, as many as there is room for.
fn cards_outline(outline: &PageOutline, room: Rect)
{
    // cast: allow a handful of columns
    let columns = ((room.width() + CARD_GAP) / (LEAST_CARD + CARD_GAP)).floor().clamp(1.0, 4.0) as u16;
    let width = (room.width() - 8.0 + CARD_GAP) / f32::from(columns) - CARD_GAP;
    // cast: allow a few dozen cards
    let rows = ((room.height() + CARD_GAP) / (CARD_HEIGHT + CARD_GAP)).floor().max(0.0) as u16;
    let places = (0..rows).flat_map(|row| return (0..columns).map(move |column| return [column, row].map(f32::from)));
    for ([column, row], name) in places.zip(NAMES.into_iter().cycle())
    {
        let corner = pos2(room.left() + column * (width + CARD_GAP), room.top() + row * (CARD_HEIGHT + CARD_GAP));
        let card = Rect::from_min_size(corner, vec2(width, CARD_HEIGHT));
        outline.card(card);
        let inner = card.shrink(13.0);
        outline.block(Rect::from_min_size(inner.min, Vec2::splat(TILE_SIDE)), 8);
        let left = inner.left() + TILE_SIDE + 11.0;
        let words = inner.right() - left;
        outline.words(pos2(left, inner.top() + 10.0), words * name, theme::SUBTITLE_SIZE);
        outline.words(pos2(left, inner.top() + 29.0), words * 0.32, theme::SMALL_SIZE);
        outline.words(pos2(inner.right() - 44.0, inner.top() + 29.0), 44.0, theme::BODY_SIZE);
        outline.block(Rect::from_min_size(pos2(inner.left(), inner.bottom() - 5.0), vec2(inner.width(), 5.0)), 2);
    }
}

/// The card with the share that is done, and the one with what to do next.
fn figures_outline(outline: &PageOutline, room: Rect)
{
    let share = Rect::from_min_size(room.min, vec2(room.width(), 296.0));
    outline.card(share);
    let inner = share.shrink(15.0);
    outline.ring(Rect::from_min_size(inner.min, Vec2::splat(132.0)));
    let beside = inner.left() + 148.0;
    for (down, width, size) in [(9.0, 0.62, theme::BODY_SIZE), (42.0, 0.5, theme::DISPLAY_SIZE), (72.0, 0.44, theme::BODY_SIZE), (92.0, 0.56, theme::BODY_SIZE)]
    {
        outline.words(pos2(beside, inner.top() + down), (inner.right() - beside) * width, size);
    }
    for (down, name) in [(162.0, 0.46), (244.0, 0.42)]
    {
        outline.words(pos2(inner.left(), inner.top() + down), inner.width() * name, theme::BODY_SIZE);
        outline.words(pos2(inner.right() - 46.0, inner.top() + down), 46.0, theme::BODY_SIZE);
        outline.block(Rect::from_min_size(pos2(inner.left(), inner.top() + down + 16.0), vec2(inner.width(), 7.0)), 3);
    }
    let next = Rect::from_min_max(pos2(room.left(), share.bottom() + CARD_GAP), room.max);
    let next = next.with_max_y((next.top() + 318.0).min(room.bottom()));
    if next.height() < 90.0
    {
        return;
    }
    outline.card(next);
    let inner = next.shrink(15.0);
    outline.words(pos2(inner.left(), inner.top() + 12.0), 96.0, theme::SUBTITLE_SIZE);
    outline.block(Rect::from_min_size(pos2(inner.right() - 62.0, inner.top()), vec2(62.0, 26.0)), theme::CONTROL_CORNER);
    next_lines(outline, inner.with_min_y(inner.top() + 52.0));
}

/// As many lines of what to do next as there is room for.
fn next_lines(outline: &PageOutline, room: Rect)
{
    // cast: allow a handful of lines
    let lines = (room.height() / NEXT_LINE).floor().max(0.0) as u16;
    for (line, name) in (0..lines).zip(NAMES.into_iter().cycle())
    {
        let top = room.top() + f32::from(line) * NEXT_LINE;
        outline.block(Rect::from_min_size(pos2(room.left(), top), Vec2::splat(28.0)), 6);
        outline.words(pos2(room.left() + 39.0, top + 5.0), room.width() * name, theme::BODY_SIZE);
        outline.words(pos2(room.left() + 39.0, top + 24.0), room.width() * name * 0.7, theme::SMALL_SIZE);
        outline.words(pos2(room.right() - 40.0, top + 5.0), 40.0, theme::SMALL_SIZE);
    }
}

/// The card with what to do next, for a page that has it by itself: at most so many lines,
/// and no more than a save usually has.
pub(super) fn next_outline(ui: &mut egui::Ui, most: usize)
{
    card(ui, |ui| {
        ui.horizontal(|ui| heading(ui, Icon::Locate, &hints::story::NEXT_UP));
        let outline = PageOutline::begin(ui, NEXT_CARD);
        // cast: allow a handful of lines
        let lines = most.min(USUAL_KINDS) as f32;
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), ABOVE_LINES + lines * NEXT_LINE), egui::Sense::hover());
        outline.words(pos2(room.left(), room.top() + 8.0), room.width() * 0.5, theme::SMALL_SIZE);
        next_lines(&outline, room.with_min_y(room.top() + ABOVE_LINES));
    });
}
