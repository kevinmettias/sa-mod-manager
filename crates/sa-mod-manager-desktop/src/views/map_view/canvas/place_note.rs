//! What is told of the place under the pointer, on one plate in the lower left
//! corner of the map: the district and where that is, whose ground it is, and
//! what waits for the player in a closed area.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::sync::Arc;
use super::super::closed_areas::{closed_color, label_of};
use super::super::ground_overlays::turf_note;
use super::super::lettering::{PLATE, PLATE_EDGE, PLATE_TEXT};
use super::super::view_controls::OVERLAY_MARGIN;
use super::super::super::icons::Icon;
use super::super::super::super::theme;
use super::super::super::super::window::{MapPanelState, ShownMap};

/// The plate grows to this width before its lines break.
const WIDEST: f32 = 440.0;
const NARROWEST: f32 = 150.0;

const EDGES: egui::Vec2 = vec2(12.0, 8.0);
const LINE_GAP: f32 = 5.0;

/// The room of the small mark that a line may begin with.
const MARK_ROOM: f32 = 19.0;
const MARK_SIDE: f32 = 13.0;
const SWATCH_SIDE: f32 = 9.0;

/// Coordinates are there to be copied, and not the first thing to read.
const QUIET: Color32 = Color32::from_rgb(158, 170, 187);

#[derive(Clone, Copy)]
enum Mark
{
    /// The colour of a gang.
    Swatch(Color32),
    Warning(Color32),
}

struct Line
{
    mark: Option<Mark>,
    words: egui::text::LayoutJob,
}

/// It stands between the small map and the legend at the foot of the map, where those
/// are.
pub(in super::super) fn place_note(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, canvas: Rect, (place, share): ([f64; 2], Option<(Option<Color32>, String)>), [small_map, legend]: [Option<Rect>; 2])
{
    let style = painter.ctx().style();
    let small = |text: String| return egui::text::LayoutJob::simple(text, FontId::proportional(theme::SMALL_SIZE), PLATE_TEXT, f32::INFINITY);
    let mut lines = vec![Line { mark: None, words: heading(&style, map.model.district_at(place), place) }];
    let turf = if panel.turf_hidden || share.is_some() { None } else { turf_note(map, place) };
    lines.extend(share.into_iter().chain(turf).map(|(color, text)| return Line { mark: color.map(Mark::Swatch), words: small(text) }));
    lines.extend(map.model.closed_at(place).map(|area| {
        let effect = area.effect_in_words();
        let text = if effect.is_empty() { label_of(area) } else { format!("{}: {effect}", label_of(area)) };
        return Line { mark: Some(Mark::Warning(closed_color(area))), words: small(text) };
    }));
    let left = small_map.map_or(canvas.left(), |plate| return plate.right()) + OVERLAY_MARGIN;
    draw_lines(painter, pos2(left, canvas.bottom() - OVERLAY_MARGIN), widest_between(left, canvas, legend), lines);
}

fn widest_between(left: f32, canvas: Rect, legend: Option<Rect>) -> f32
{
    let end = legend.map_or(canvas.right(), |legend| return legend.left());
    return (end - left - OVERLAY_MARGIN).clamp(NARROWEST, WIDEST);
}

/// `Ganton   2495, -1687`, or the numbers alone where nothing has a name.
fn heading(style: &egui::Style, district: Option<&str>, [x, y]: [f64; 2]) -> egui::text::LayoutJob
{
    let mut words = egui::text::LayoutJob::default();
    let format = |font_id: FontId, color: Color32| return egui::TextFormat { font_id, color, ..Default::default() };
    if let Some(district) = district
    {
        words.append(district, 0.0, format(theme::strong_font(style, theme::BODY_SIZE), PLATE_TEXT));
    }
    let before = if district.is_some() { 12.0 } else { 0.0 };
    words.append(&format!("{x:.0}, {y:.0}"), before, format(FontId::proportional(theme::SMALL_SIZE), QUIET));
    return words;
}

/// Draw the lines on a plate that stands on `corner`, and return the plate.
fn draw_lines(painter: &egui::Painter, corner: Pos2, widest: f32, lines: Vec<Line>) -> Rect
{
    let room_before = |mark: Option<Mark>| return if mark.is_some() { MARK_ROOM } else { 0.0 };
    let laid: Vec<(Option<Mark>, Arc<egui::Galley>)> = lines
        .into_iter()
        .map(|Line { mark, mut words }| {
            words.wrap.max_width = widest - EDGES.x * 2.0 - room_before(mark);
            return (mark, painter.layout_job(words));
        })
        .collect();
    let width = laid.iter().map(|(mark, words)| return room_before(*mark) + words.size().x).fold(0.0, f32::max);
    let height = laid.iter().map(|(_, words)| return words.size().y + LINE_GAP).sum::<f32>() - LINE_GAP;
    let size = vec2(width + EDGES.x * 2.0, height + EDGES.y * 2.0);
    let plate = Rect::from_min_size(pos2(corner.x, corner.y - size.y), size);
    painter.rect(plate, CornerRadius::same(theme::CONTROL_CORNER), PLATE, Stroke::new(1.0_f32, PLATE_EDGE), egui::StrokeKind::Inside);
    let (left, mut top) = (plate.left() + EDGES.x, plate.top() + EDGES.y);
    for (mark, words) in laid
    {
        let first_row = words.rows.first().map_or(words.size().y, |row| return row.rect.height());
        let middle = pos2(left + SWATCH_SIDE / 2.0 + 1.0, top + first_row / 2.0);
        match mark
        {
            Some(Mark::Swatch(color)) =>
            {
                painter.rect_filled(Rect::from_center_size(middle, vec2(SWATCH_SIDE, SWATCH_SIDE)), CornerRadius::same(2), color);
            }
            Some(Mark::Warning(color)) => Icon::Warning.paint(painter, middle, MARK_SIDE, color),
            None =>
            {}
        }
        let down = words.size().y + LINE_GAP;
        painter.galley(pos2(left + room_before(mark), top), words, PLATE_TEXT);
        top += down;
    }
    return plate;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(60.0, 100.0), max: pos2(1080.0, 720.0) };

    fn plate_of(widest: f32, texts: &[(Option<Mark>, &str)]) -> Rect
    {
        let context = egui::Context::default();
        let mut plate = Rect::NOTHING;
        let _ = context.run(egui::RawInput::default(), |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), CANVAS);
            let font = FontId::proportional(theme::SMALL_SIZE);
            let line = |(mark, text): &(Option<Mark>, &str)| {
                return Line { mark: *mark, words: egui::text::LayoutJob::simple((*text).to_string(), font.clone(), PLATE_TEXT, f32::INFINITY) };
            };
            plate = draw_lines(&painter, pos2(72.0, 708.0), widest, texts.iter().map(line).collect());
        });
        return plate;
    }

    #[test]
    fn a_long_line_breaks_before_the_legend_and_the_plate_grows_upwards()
    {
        let legend = Rect::from_min_max(pos2(319.0, 680.0), pos2(835.0, 708.0));
        let widest = widest_between(CANVAS.left() + OVERLAY_MARGIN, CANVAS, Some(legend));
        let long = (Some(Mark::Warning(Color32::RED)), "San Fierro is closed until \u{201c}The Green Sabre\u{201d}: 4 wanted stars at once, roads barred");
        let (short, tall) = (plate_of(widest, &[(None, "Ganton")]), plate_of(widest, &[(None, "Ganton"), long]));
        assert!(tall.right() < legend.left(), "{tall:?} reaches the legend");
        assert_eq!((short.bottom(), tall.bottom()), (708.0, 708.0));
        assert!(tall.height() > short.height() * 2.0 && short.width() < tall.width());
        assert!(plate_of(WIDEST, &[long]).height() < tall.height(), "without a legend it has more room");
    }

    #[test]
    fn a_map_without_room_beside_the_legend_still_has_a_plate()
    {
        assert_eq!(widest_between(CANVAS.left() + OVERLAY_MARGIN, CANVAS, Some(Rect::from_min_max(pos2(70.0, 680.0), pos2(900.0, 708.0)))), NARROWEST);
        assert_eq!(widest_between(CANVAS.left() + OVERLAY_MARGIN, CANVAS, None), WIDEST);
    }
}
