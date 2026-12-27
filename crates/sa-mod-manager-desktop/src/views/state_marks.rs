//! How done, missing and unknown items look in the checklist and on the map,
//! the marker shapes that tell the map's categories apart, and progress bars.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use crate::capabilities::progress::{Availability, Urgency};
use crate::capabilities::world_map::{MapMarker, MarkerState};

const DONE: Color32 = Color32::from_rgb(92, 184, 92);
const MISSING: Color32 = Color32::from_rgb(240, 110, 60);
const UNKNOWN: Color32 = Color32::from_rgb(150, 156, 168);
const ENDS_NEXT: Color32 = Color32::from_rgb(255, 204, 64);
const ENDS_SOON: Color32 = Color32::from_rgb(232, 184, 74);
const ENDS_LATER: Color32 = Color32::from_rgb(196, 168, 108);
const MISSED: Color32 = Color32::from_rgb(214, 104, 112);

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

/// The colour of something that ends, by how soon.
pub(super) fn urgency_color(urgency: Urgency) -> Color32
{
    return match urgency
    {
        Urgency::Next => ENDS_NEXT,
        Urgency::Near => ENDS_SOON,
        Urgency::Far => ENDS_LATER,
    };
}

/// The colour of a marker: its state, and paler when the story does not let it
/// be done now.
pub(super) fn marker_color(marker: &MapMarker) -> Color32
{
    return match marker.standing.as_ref().map(|standing| return &standing.availability)
    {
        Some(Availability::Later(_)) if marker.state != MarkerState::Done => COMES_LATER,
        Some(Availability::Missed { .. }) if marker.state != MarkerState::Done => MISSED,
        _ => state_color(marker.state),
    };
}

/// What comes later in the story, on the map.
pub(super) const COMES_LATER: Color32 = Color32::from_rgb(150, 116, 104);

/// The ring around a marker whose time ends; none around the others.
pub(super) fn ending_ring(marker: &MapMarker) -> Option<Stroke>
{
    let ending = marker.standing.as_ref()?.availability.ending()?;
    return Some(Stroke::new(2.0_f32, urgency_color(ending.urgency())));
}

pub(super) fn missed_color() -> Color32
{
    return MISSED;
}

/// The colour that tells an item apart by when it can be done; none for one
/// that can be done now and stays.
pub(super) fn availability_color(availability: &Availability) -> Option<Color32>
{
    return match availability
    {
        Availability::Now { .. } => availability.ending().map(|ending| return urgency_color(ending.urgency())),
        Availability::Missed { .. } => Some(MISSED),
        Availability::Later(_) | Availability::Unsaid => None,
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

/// The part of a mark's radius that what is inside it takes.
const CORE_SHARE: f32 = 0.42;

/// The height of a symbol against the radius of its badge.
const SYMBOL_SHARE: f32 = 1.35;

/// The outlines that tell categories apart, in the order the map lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkShape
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

    fn paint(self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32)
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

/// What is drawn inside a shape once every shape has had its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkCore
{
    Empty,
    DarkDot,
    LightDot,
    Bar,
    Post,
}

/// The sign of one category on the map: a shape and what is inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CategoryMark
{
    shape: MarkShape,
    core: MarkCore,
}

impl CategoryMark
{
    /// The mark that stands for a state and for no category.
    pub(super) const PLAIN: CategoryMark = CategoryMark { shape: MarkShape::Circle, core: MarkCore::Empty };

    const CORES: [MarkCore; 5] =
        [MarkCore::Empty, MarkCore::DarkDot, MarkCore::LightDot, MarkCore::Bar, MarkCore::Post];

    /// The mark of the category at `index`; they repeat after the last.
    pub(super) fn of_category(index: usize) -> Self
    {
        let marks = Self::CORES
            .into_iter()
            .flat_map(|core| return MarkShape::ALL.map(|shape| return CategoryMark { shape, core }));
        return marks.cycle().nth(index).unwrap_or(Self::PLAIN);
    }

    pub(super) fn paint(self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32)
    {
        self.shape.paint(painter, center, radius, color);
        let reach = radius * CORE_SHARE;
        match self.core
        {
            MarkCore::Empty =>
            {}
            MarkCore::DarkDot =>
            {
                painter.circle_filled(center, reach, OUTLINE);
            }
            MarkCore::LightDot =>
            {
                painter.circle_filled(center, reach, Color32::WHITE);
            }
            MarkCore::Bar =>
            {
                let ends = [pos2(center.x - reach * 1.4, center.y), pos2(center.x + reach * 1.4, center.y)];
                painter.line_segment(ends, Stroke::new(reach, OUTLINE));
            }
            MarkCore::Post =>
            {
                let ends = [pos2(center.x, center.y - reach * 1.4), pos2(center.x, center.y + reach * 1.4)];
                painter.line_segment(ends, Stroke::new(reach, OUTLINE));
            }
        }
    }
}

/// A badge in the color of the state with a category's symbol in it.
pub(super) fn paint_symbol(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, symbol: &str)
{
    painter.circle(center, radius, color, Stroke::new(1.5_f32, OUTLINE));
    let galley = painter.layout_no_wrap(symbol.to_string(), FontId::proportional(radius * SYMBOL_SHARE), OUTLINE);
    // The mesh bounds are those of the drawn character, which a line of text
    // does not center.
    let drawn = galley.mesh_bounds.center();
    let corner = Pos2::new(center.x - drawn.x, center.y - drawn.y);
    painter.galley(corner, galley, OUTLINE);
}

/// One mark as wide as a letter, in a line of text.
pub(super) fn mark_icon(ui: &mut egui::Ui, mark: CategoryMark, color: Color32) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), egui::Sense::hover());
    mark.paint(ui.painter(), cell.center(), LIST_MARK, color);
    return response;
}

/// A mark with the word that explains it, which stay on one line.
pub(super) fn legend_entry(ui: &mut egui::Ui, color: Color32, word: &str)
{
    let font = egui::TextStyle::Body.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(word.to_string(), font, color).size().x;
    let gap = ui.spacing().item_spacing.x;
    if ui.available_size_before_wrap().x < MARK_CELL + gap + text
    {
        ui.end_row();
    }
    mark_icon(ui, CategoryMark::PLAIN, color);
    ui.weak(word);
}

/// The checklist's own icon, framed when the user asked for another state: a filled dot with a tick when done, an empty ring
/// when missing, a dash when the save does not say.
pub(super) fn checklist_box(ui: &mut egui::Ui, state: MarkerState, can_click: bool, is_asked: bool) -> egui::Response
{
    let sense = if can_click { egui::Sense::click() } else { egui::Sense::hover() };
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), sense);
    if can_click && response.hovered()
    {
        ui.painter().rect_filled(cell, CornerRadius::same(3), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    if is_asked
    {
        let ring = Stroke::new(1.5_f32, ui.visuals().selection.bg_fill);
        ui.painter().rect_stroke(cell, CornerRadius::same(3), ring, egui::StrokeKind::Inside);
    }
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
    return response.on_hover_text(state_word(state));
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
    fn no_two_categories_of_a_game_share_a_mark()
    {
        let marks: Vec<CategoryMark> = (0..30).map(CategoryMark::of_category).collect();
        for (index, mark) in marks.iter().enumerate()
        {
            assert_eq!(marks.iter().position(|other| return other == mark), Some(index));
        }
        assert_eq!(CategoryMark::of_category(30), CategoryMark::PLAIN, "then they start again");
    }

    #[test]
    fn a_share_of_nothing_is_empty()
    {
        assert_eq!(share_of(3, 0).total_cmp(&0.0), std::cmp::Ordering::Equal);
        assert_eq!(share_of(1, 4).total_cmp(&0.25), std::cmp::Ordering::Equal);
    }
}
