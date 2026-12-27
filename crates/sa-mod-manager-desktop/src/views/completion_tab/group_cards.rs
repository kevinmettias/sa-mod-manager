//! The groups of the checklist as cards beside each other. An open one has its
//! items on a plate below its row, so no card moves when it is opened.

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, Vec2, pos2, vec2};
use super::listing::{EXTRA_CONTENT, ItemGroup};
use super::super::cards::CARD_GAP;
use super::super::icons::Icon;
use super::super::progress_marks::{paint_bar, paint_tile, share_of};
use super::super::state_marks::CategoryLook;
use super::super::super::theme::{self, colors};

const CARD_HEIGHT: f32 = 78.0;
const PADDING: f32 = 13.0;
const TILE_SIDE: f32 = 36.0;
const CARD_BAR: f32 = 5.0;
/// Between what is left, what can be done now and what ends.
const WORDS_GAP: f32 = 9.0;

/// The narrowest card whose name and figures still read well.
const LEAST_CARD: f32 = 300.0;

/// A card is not made wider than this to have its name in full.
const MOST_CARD: f32 = 420.0;

/// The sign on the tile of a group.
#[derive(Clone, Copy)]
pub(super) enum GroupSign<'a>
{
    Category(CategoryLook<'a>),
    /// A district, a part of the story, or the list of the nearest items.
    Kind(Icon),
}

/// How many columns of at least `least` fit `width`, with a gap between them,
/// and how wide each is then.
pub(super) fn columns_in(width: f32, least: f32, gap: f32) -> (usize, f32)
{
    // cast: allow the column count is a handful, and a negative width gives none
    let count = ((width + gap) / (least + gap)).floor().max(1.0) as u16;
    let taken = gap * (f32::from(count) - 1.0);
    return (usize::from(count), ((width - taken) / f32::from(count)).max(0.0));
}

/// The columns of so many cards, and the width of one. Where the page is high
/// enough for all of them, there are fewer in a row and each has more room.
pub(super) fn card_columns(room: Vec2, cards: usize) -> (usize, f32)
{
    let (mut columns, mut width) = columns_in(room.x, LEAST_CARD, CARD_GAP);
    while let Some(fewer) = columns.checked_sub(1).filter(|fewer| return *fewer > 0)
    {
        // cast: allow the counts of columns and rows are a handful
        let (across, rows) = (fewer as f32, cards.div_ceil(fewer) as f32);
        let wider = (room.x - CARD_GAP * (across - 1.0)) / across;
        if wider > MOST_CARD || rows * (CARD_HEIGHT + CARD_GAP) > room.y
        {
            break;
        }
        (columns, width) = (fewer, wider);
    }
    return (columns, width);
}

/// One group. Returns whether it was clicked.
pub(super) fn group_card(ui: &mut egui::Ui, width: f32, group: &ItemGroup, sign: GroupSign<'_>, is_open: bool) -> bool
{
    let (card, response) = ui.allocate_exact_size(vec2(width, CARD_HEIGHT), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, &group.name);
    });
    if !ui.is_rect_visible(card)
    {
        return response.clicked();
    }
    let colors = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    let is_complete = group.total > 0 && group.done >= group.total;
    let fill = if is_near { colors.hovered } else { colors.surface };
    let edge = match (is_open, is_near)
    {
        (true, _) => Stroke::new(1.5_f32, colors.accent),
        (false, true) => Stroke::new(1.0_f32, colors.faint),
        (false, false) => Stroke::new(1.0_f32, colors.line),
    };
    let painter = ui.painter().clone();
    painter.rect(card, CornerRadius::same(theme::CARD_CORNER), fill, edge, egui::StrokeKind::Inside);

    let tile = Rect::from_min_size(pos2(card.left() + PADDING, card.top() + PADDING), Vec2::splat(TILE_SIDE));
    match sign
    {
        GroupSign::Category(look) => look.paint_tile(&painter, tile),
        GroupSign::Kind(icon) =>
        {
            paint_tile(&painter, tile, colors.chosen);
            icon.paint(&painter, tile.center(), TILE_SIDE * 0.55, colors.accent);
        }
    }

    let first_line = card.top() + PADDING + 9.0;
    let second_line = first_line + 20.0;
    let arrow = pos2(card.right() - PADDING - 5.0, first_line);
    let turned = if is_open { Icon::ChevronUp } else { Icon::ChevronDown };
    turned.paint(&painter, arrow, 14.0, if is_open { colors.accent } else { colors.faint });
    let right = arrow.x - 13.0;
    let line = |text: &str, font: egui::FontId, color: Color32, room: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        return ui.fonts(|fonts| return fonts.layout_job(job));
    };
    let ink = if is_complete { colors.done } else { colors.text };
    let small = egui::FontId::proportional(theme::SMALL_SIZE);
    let count = line(&format!("{} / {}", group.done, group.total), theme::strong_font(ui.style(), theme::BODY_SIZE), ink, 120.0);
    let percent = line(&format!("{:.0}%", group.percent), small.clone(), if is_complete { colors.done } else { colors.muted }, 60.0);
    let left = tile.right() + 11.0;
    let name = line(&group.name, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, right - count.size().x - 10.0 - left);
    let words = {
        let mut job = egui::text::LayoutJob::default();
        job.append(&group.left, 0.0, egui::TextFormat::simple(small.clone(), colors.muted));
        if let Some(now) = group.open.now_in_words()
        {
            // Where something waits to be done, the eye finds it first.
            let format = match group.open.now
            {
                0 => egui::TextFormat::simple(small.clone(), theme::mixed(colors.muted, colors.faint, 0.6)),
                _ => egui::TextFormat::simple(theme::strong_font(ui.style(), theme::SMALL_SIZE), theme::ink(ui, colors.accent)),
            };
            job.append(&now, WORDS_GAP, format);
        }
        if let Some(ending) = group.open.ending_in_words()
        {
            let format = egui::TextFormat::simple(theme::strong_font(ui.style(), theme::SMALL_SIZE), theme::ink(ui, colors.warning));
            job.append(&ending, WORDS_GAP, format);
        }
        if group.is_extra
        {
            job.append(EXTRA_CONTENT, WORDS_GAP, egui::TextFormat::simple(small.clone(), colors.faint));
        }
        job.wrap = egui::text::TextWrapping::truncate_at_width((card.right() - PADDING - percent.size().x - 10.0 - left).max(0.0));
        ui.fonts(|fonts| return fonts.layout_job(job))
    };
    painter.galley(pos2(right - count.size().x, first_line - count.size().y / 2.0), count, ink);
    painter.galley(pos2(card.right() - PADDING - percent.size().x, second_line - percent.size().y / 2.0), percent, colors.muted);
    painter.galley(pos2(left, first_line - name.size().y / 2.0), name, colors.text);
    painter.galley(pos2(left, second_line - words.size().y / 2.0), words, colors.muted);

    let bar = Rect::from_min_max(
        pos2(card.left() + PADDING, card.bottom() - PADDING - CARD_BAR),
        pos2(card.right() - PADDING, card.bottom() - PADDING),
    );
    paint_bar(&painter, bar, share_of(group.done, group.total), [colors.done, if is_near { colors.pressed } else { colors.line }]);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = response.on_hover_ui(|ui| {
        ui.strong(&group.name);
        ui.label(group.left_in_words());
        ui.weak(format!("{:.2}%", group.percent));
    });
    return response.clicked();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn columns_follow_the_width_and_never_vanish()
    {
        assert_eq!(columns_in(0.0, 300.0, 10.0).0, 1);
        assert_eq!(columns_in(609.0, 300.0, 10.0).0, 1);
        let (count, width) = columns_in(610.0, 300.0, 10.0);
        assert_eq!(count, 2);
        assert!((width - 300.0).abs() < 0.01);
        let (count, width) = columns_in(1000.0, 300.0, 10.0);
        assert_eq!(count, 3);
        assert!((width * 3.0 + 20.0 - 1000.0).abs() < 0.01, "the cards fill the row");
    }

    #[test]
    fn a_high_page_has_wider_cards_in_more_rows()
    {
        let columns = |height: f32| return card_columns(vec2(1626.0, height), 26).0;
        assert_eq!(columns(1180.0), 4, "seven rows of four fit");
        assert_eq!(columns(560.0), 5, "six rows of five are less to scroll");
        let (count, width) = card_columns(vec2(1626.0, 5000.0), 4);
        assert!(count == 4 && width <= MOST_CARD, "a card grows no wider than it needs");
        assert_eq!(card_columns(vec2(200.0, 100.0), 0).0, 1);
    }
}
