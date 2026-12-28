//! The card with the progress while the save is read: the ring with its figures, the
//! categories that are nearest to their end, and the last sessions.

use eframe::egui::{self, Rect, Vec2, pos2, vec2};
use super::progress_card::RING_SIDE;
use super::super::page_outline::PageOutline;
use super::super::super::theme;

/// The name that the outline of the card is kept by.
pub(super) const CARD: &str = "your progress";

/// Where the categories begin below the heading, and the line of one of them with the room
/// to the next.
const ABOVE_CATEGORIES: f32 = 207.0;
const CATEGORY_STEP: f32 = 36.0;
const CATEGORIES: [f32; 6] = [0.3, 0.22, 0.24, 0.12, 0.27, 0.25];
const LEAST_CATEGORIES: f32 = 5.0;

/// What the heading of the sessions and the line of one of them take.
const SESSION_HEADING: f32 = 30.0;
const SESSION_STEP: f32 = 46.0;
const SESSIONS: [f32; 3] = [0.45, 0.38, 0.2];

/// The buttons at the foot, with the room above them.
const FOOT: f32 = 40.0;

/// In as much room as there is, and in no less than the figures and the categories need.
pub(super) fn progress_outline(ui: &mut egui::Ui, height: f32)
{
    let height = height.max(ABOVE_CATEGORIES + LEAST_CATEGORIES * CATEGORY_STEP + FOOT);
    let outline = PageOutline::begin(ui, CARD);
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let at = |left: f32, down: f32| return pos2(room.left() + left, room.top() + down);
    outline.ring(Rect::from_min_size(room.min, Vec2::splat(RING_SIDE)));
    let beside = RING_SIDE + 14.0;
    let width = room.width() - beside;
    for (down, share, size) in [(30.0, 0.32, theme::DISPLAY_SIZE), (60.0, 0.36, theme::SMALL_SIZE), (89.0, 0.34, theme::BODY_SIZE)]
    {
        outline.words(at(beside, down), width * share, size);
    }
    outline.words(at(room.width() - 44.0, 89.0), 44.0, theme::BODY_SIZE);
    outline.block(Rect::from_min_size(at(beside, 105.0), vec2(width, 10.0)), 3);
    outline.words(at(0.0, 134.0), 116.0, theme::TINY_SIZE);
    outline.block(Rect::from_min_size(at(0.0, 147.0), vec2(168.0, 28.0)), theme::CONTROL_CORNER);
    outline.words(at(0.0, 192.0), 104.0, theme::TINY_SIZE);
    let foot = height - FOOT;
    for (name, line) in CATEGORIES.into_iter().zip(0_u8..)
    {
        let top = ABOVE_CATEGORIES + f32::from(line) * CATEGORY_STEP;
        if top + CATEGORY_STEP > foot
        {
            break;
        }
        outline.block(Rect::from_min_size(at(0.0, top + 1.0), Vec2::splat(26.0)), 6);
        outline.words(at(35.0, top + 10.0), room.width() * name, theme::BODY_SIZE);
        outline.words(at(room.width() - 46.0, top + 10.0), 46.0, theme::SMALL_SIZE);
        outline.block(Rect::from_min_size(at(35.0, top + 23.0), vec2(room.width() - 35.0, 4.0)), 2);
    }
    let sessions = ABOVE_CATEGORIES + CATEGORY_STEP * 6.0 + SESSION_HEADING;
    if sessions + SESSION_STEP <= foot
    {
        outline.words(at(0.0, sessions - 11.0), 118.0, theme::TINY_SIZE);
    }
    for (name, line) in SESSIONS.into_iter().zip(0_u8..)
    {
        let top = sessions + f32::from(line) * SESSION_STEP;
        if top + SESSION_STEP > foot
        {
            break;
        }
        outline.block(Rect::from_min_size(at(0.0, top + 4.0), Vec2::splat(28.0)), 6);
        outline.words(at(39.0, top + 9.0), 160.0, theme::BODY_SIZE);
        outline.words(at(39.0, top + 28.0), room.width() * name, theme::SMALL_SIZE);
        outline.words(at(room.width() - 20.0, top + 9.0), 20.0, theme::SMALL_SIZE);
    }
    outline.block(Rect::from_min_size(at(0.0, height - 28.0), vec2(160.0, 28.0)), theme::CONTROL_CORNER);
}
