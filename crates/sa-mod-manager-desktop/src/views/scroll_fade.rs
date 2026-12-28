//! The soft end of a list that goes on: its rows fade into the page where there is
//! more above or below, and no row is cut through hard.

use eframe::egui::{self, Color32, Rect, pos2, vec2};
use egui::scroll_area::ScrollAreaOutput;
use super::super::theme::colors;

/// How much of the list the fade takes at the most, and it takes no more than is
/// still to come.
const FADE_HEIGHT: f32 = 30.0;

/// How tall the fades of a list are, at its top and at its bottom.
fn fade_heights(scrolled: f32, content: f32, room: f32) -> [f32; 2]
{
    let below = content - room - scrolled;
    return [scrolled, below].map(|hidden| return hidden.clamp(0.0, FADE_HEIGHT.min(room / 3.0)));
}

/// Before a list that fades: no row may show beyond its ends, as a few points of
/// one do otherwise.
pub(super) fn end_exactly(ui: &mut egui::Ui)
{
    ui.visuals_mut().clip_rect_margin = 0.0;
}

/// Let the rows of a list fade out at the ends where it goes on.
pub(super) fn fade_ends<Drawn>(ui: &egui::Ui, list: &ScrollAreaOutput<Drawn>)
{
    fade(ui, list, FadedEnds::Both, ui.visuals().panel_fill);
}

/// The same for a list on a ground of its own, such as a window's or a card's.
pub(super) fn fade_ends_on<Drawn>(ui: &egui::Ui, list: &ScrollAreaOutput<Drawn>, ground: Color32)
{
    fade(ui, list, FadedEnds::Both, ground);
}

fn fade<Drawn>(ui: &egui::Ui, list: &ScrollAreaOutput<Drawn>, ends: FadedEnds, ground: Color32)
{
    // The line around a card lies on the very edge of the list.
    let room = list.inner_rect.expand2(vec2(1.0, 0.0));
    let [above, below] = fade_heights(list.state.offset.y, list.content_size.y, room.height());
    let above = if ends == FadedEnds::Both { above } else { 0.0 };
    // The outer edge of each, and where it has faded away.
    for (edge, inner) in [(room.top(), room.top() + above), (room.bottom(), room.bottom() - below)]
    {
        if (edge - inner).abs() > 0.5
        {
            paint_fade(ui.painter(), room, [edge, inner], ground);
        }
    }
}

/// Which ends of a list fade.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FadedEnds
{
    Both,
    /// A head stays in place at the upper one and must be read.
    Lower,
}

/// A list that fades out at the ends where it goes on.
pub(super) fn show_faded<Drawn>(ui: &mut egui::Ui, area: egui::ScrollArea, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> ScrollAreaOutput<Drawn>
{
    return show_faded_at(ui, area, FadedEnds::Both, draw);
}

/// The same for a list that says which of its ends fade.
pub(super) fn show_faded_at<Drawn>(
    ui: &mut egui::Ui,
    area: egui::ScrollArea,
    ends: FadedEnds,
    draw: impl FnOnce(&mut egui::Ui) -> Drawn,
) -> ScrollAreaOutput<Drawn>
{
    end_exactly(ui);
    let list = area.show(ui, draw);
    fade(ui, &list, ends, ui.visuals().panel_fill);
    return list;
}

/// A list in a card that lies over the page.
pub(super) fn show_faded_in_card<Drawn>(ui: &mut egui::Ui, area: egui::ScrollArea, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> ScrollAreaOutput<Drawn>
{
    end_exactly(ui);
    let list = area.show(ui, draw);
    fade(ui, &list, FadedEnds::Both, colors(ui).surface);
    return list;
}

fn paint_fade(painter: &egui::Painter, room: Rect, [edge, inner]: [f32; 2], ground: Color32)
{
    let mut fade = egui::Mesh::default();
    // A list that ends within a pixel is cut off behind that pixel, so the fade covers it whole.
    let pixel = (edge - inner).signum() / painter.ctx().pixels_per_point();
    for (y, color) in [(edge + pixel, ground), (edge, ground), (inner, Color32::TRANSPARENT)]
    {
        fade.colored_vertex(pos2(room.left(), y), color);
        fade.colored_vertex(pos2(room.right(), y), color);
    }
    for [one, two, three] in [[0, 1, 2], [1, 2, 3], [2, 3, 4], [3, 4, 5]]
    {
        fade.add_triangle(one, two, three);
    }
    painter.add(fade);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_list_fades_only_where_it_goes_on()
    {
        assert_eq!(fade_heights(0.0, 200.0, 300.0), [0.0, 0.0], "all of it is in sight");
        assert_eq!(fade_heights(0.0, 900.0, 300.0), [0.0, FADE_HEIGHT], "at its top");
        assert_eq!(fade_heights(250.0, 900.0, 300.0), [FADE_HEIGHT, FADE_HEIGHT]);
        assert_eq!(fade_heights(600.0, 900.0, 300.0), [FADE_HEIGHT, 0.0], "at its end");
        assert_eq!(fade_heights(590.0, 900.0, 300.0), [FADE_HEIGHT, 10.0], "the last bit comes in softly");
        assert_eq!(fade_heights(0.0, 900.0, 30.0), [0.0, 10.0], "a low list keeps a row that can be read");
    }
}
