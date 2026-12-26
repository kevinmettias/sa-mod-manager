//! How done, missing and unknown items look in the checklist and on the map,
//! the marker shapes that tell the map's categories apart, and progress bars.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use crate::capabilities::world_map::MarkerState;

const DONE: Color32 = Color32::from_rgb(92, 184, 92);
const MISSING: Color32 = Color32::from_rgb(240, 110, 60);
const UNKNOWN: Color32 = Color32::from_rgb(150, 156, 168);

/// The room one mark takes in a line of text.
const MARK_CELL: f32 = 16.0;

/// Half a mark's size in a list.
const LIST_MARK: f32 = 5.0;

const OUTLINE: Color32 = Color32::from_rgb(20, 22, 28);

const BAR_HEIGHT: f32 = 10.0;

pub(super) fn state_color(state: MarkerState) -> Color32
{
    return match state
    {
        MarkerState::Done => DONE,
        MarkerState::Missing => MISSING,
        MarkerState::Unknown => UNKNOWN,
    };
}

pub(super) fn state_word(state: MarkerState) -> &'static str
{
    return match state
    {
        MarkerState::Done => "done",
        MarkerState::Missing => "missing",
        MarkerState::Unknown => "not recorded",
    };
}

/// The outlines that tell categories apart, in the order the map lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarkShape
{
    Circle,
    Square,
    Diamond,
    Triangle,
    Hexagon,
    Wedge,
}

impl MarkShape
{
    const ALL: [MarkShape; 6] =
    [
        MarkShape::Circle,
        MarkShape::Square,
        MarkShape::Diamond,
        MarkShape::Triangle,
        MarkShape::Hexagon,
        MarkShape::Wedge,
    ];

    /// The shape of the category at `index`; they repeat after the last.
    pub(super) fn of_category(index: usize) -> Self
    {
        return Self::ALL.iter().cycle().nth(index).copied().unwrap_or(MarkShape::Circle);
    }

    /// The corners of the shape around the origin, about one unit from it.
    fn corners(self) -> Vec<Vec2>
    {
        return match self
        {
            MarkShape::Circle => Vec::new(),
            MarkShape::Square => vec![vec2(-0.85, -0.85), vec2(0.85, -0.85), vec2(0.85, 0.85), vec2(-0.85, 0.85)],
            MarkShape::Diamond => vec![vec2(0.0, -1.2), vec2(1.2, 0.0), vec2(0.0, 1.2), vec2(-1.2, 0.0)],
            MarkShape::Triangle => vec![vec2(0.0, -1.2), vec2(1.15, 0.85), vec2(-1.15, 0.85)],
            MarkShape::Hexagon => vec![
                vec2(-0.55, -0.95), vec2(0.55, -0.95), vec2(1.1, 0.0),
                vec2(0.55, 0.95), vec2(-0.55, 0.95), vec2(-1.1, 0.0),
            ],
            MarkShape::Wedge => vec![vec2(-1.15, -0.85), vec2(1.15, -0.85), vec2(0.0, 1.2)],
        };
    }

    pub(super) fn paint(self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32)
    {
        let outline = Stroke::new(1.2_f32, OUTLINE);
        let corners = self.corners();
        if corners.is_empty()
        {
            painter.circle(center, radius, color, outline);
            return;
        }
        let points = corners
            .into_iter()
            .map(|corner| return pos2(center.x + corner.x * radius, center.y + corner.y * radius))
            .collect();
        painter.add(Shape::convex_polygon(points, color, outline));
    }
}

/// One mark as wide as a letter, in a line of text.
pub(super) fn mark_icon(ui: &mut egui::Ui, shape: MarkShape, color: Color32) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), egui::Sense::hover());
    shape.paint(ui.painter(), cell.center(), LIST_MARK, color);
    return response;
}

/// The checklist's own icon: a filled dot with a tick when done, an empty ring
/// when missing, a dash when the save does not say.
pub(super) fn checklist_icon(ui: &mut egui::Ui, state: MarkerState)
{
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), egui::Sense::hover());
    let center = cell.center();
    let from_center = |x: f32, y: f32| return pos2(center.x + x, center.y + y);
    let color = state_color(state);
    let painter = ui.painter();
    match state
    {
        MarkerState::Done =>
        {
            painter.circle_filled(center, LIST_MARK + 1.0, color);
            let tick = Stroke::new(1.6_f32, Color32::WHITE);
            painter.line_segment([from_center(-2.8, 0.2), from_center(-0.8, 2.4)], tick);
            painter.line_segment([from_center(-0.8, 2.4), from_center(3.0, -2.2)], tick);
        }
        MarkerState::Missing =>
        {
            painter.circle_stroke(center, LIST_MARK, Stroke::new(1.8_f32, color));
        }
        MarkerState::Unknown =>
        {
            painter.circle_stroke(center, LIST_MARK, Stroke::new(1.2_f32, color));
            painter.line_segment([from_center(-2.0, 0.0), from_center(2.0, 0.0)], Stroke::new(1.6_f32, color));
        }
    }
    response.on_hover_text(state_word(state));
}

/// A thin bar for a share between 0 and 1.
pub(super) fn progress_bar(ui: &mut egui::Ui, width: f32, share: f32) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(vec2(width, BAR_HEIGHT), egui::Sense::hover());
    let rounding = CornerRadius::same(3);
    ui.painter().rect_filled(cell, rounding, ui.visuals().extreme_bg_color);
    let filled = cell.width() * share.clamp(0.0, 1.0);
    if filled > 0.0
    {
        let done = Rect::from_min_max(cell.min, pos2(cell.min.x + filled, cell.max.y));
        ui.painter().rect_filled(done, rounding, DONE);
    }
    ui.painter().rect_stroke(
        cell,
        rounding,
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    return response;
}

/// The share `part` is of `whole`, for a progress bar.
pub(super) fn share_of(part: usize, whole: usize) -> f32
{
    let (Ok(part), Ok(whole)) = (u16::try_from(part), u16::try_from(whole)) else
    {
        return 0.0;
    };
    return if whole == 0 { 0.0 } else { f32::from(part) / f32::from(whole) };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn neighbouring_categories_never_share_a_shape()
    {
        for index in 0..20
        {
            assert_ne!(
                MarkShape::of_category(index),
                MarkShape::of_category(index + 1),
                "category {index}"
            );
        }
    }

    #[test]
    fn a_share_of_nothing_is_empty()
    {
        assert_eq!(share_of(3, 0).total_cmp(&0.0), std::cmp::Ordering::Equal);
        assert_eq!(share_of(1, 4).total_cmp(&0.25), std::cmp::Ordering::Equal);
    }
}
