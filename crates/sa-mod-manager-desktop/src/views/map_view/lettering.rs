//! What is written on the map: the names of the districts, and short notes on
//! plates that can be read on any part of the picture.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use super::super::super::theme;
use super::super::super::window::DistrictLabel;

const NAME_COLOR: Color32 = Color32::from_rgb(250, 251, 253);
const HALO: Color32 = Color32::from_rgba_premultiplied(8, 11, 16, 165);

/// The size of a district's name, by how large the district is on the screen.
const SMALLEST_NAME: f32 = 12.0;
const LARGEST_NAME: f32 = 19.0;
/// The part of a district's width its name takes at the most, when it can.
const NAME_SHARE: f32 = 0.12;

/// The part of the canvas a district may fill and still be named: from inside
/// one, the names of its parts say more.
const MOST_OF_CANVAS: f32 = 0.85;

/// How much a name may be wider than its district.
const NAME_OVERHANG: f32 = 1.25;

/// The room two names keep between each other.
const NAME_ROOM: f32 = 14.0;

const PLATE: Color32 = Color32::from_rgba_premultiplied(17, 21, 28, 225);
const PLATE_EDGE: Color32 = Color32::from_rgb(58, 68, 82);
const PLATE_TEXT: Color32 = Color32::from_rgb(232, 237, 244);

/// Name the districts that are large enough on the screen, the larger ones
/// first, and no two over each other.
pub(super) fn draw_district_names(painter: &egui::Painter, districts: &[DistrictLabel], placed: Rect)
{
    let canvas = painter.clip_rect();
    let style = painter.ctx().style();
    let mut taken: Vec<Rect> = Vec::new();
    for district in districts
    {
        let size = vec2(district.size.x * placed.width(), district.size.y * placed.height());
        let middle = placed.lerp_inside(district.middle.to_vec2());
        if size.x > canvas.width() * MOST_OF_CANVAS || size.y > canvas.height() * MOST_OF_CANVAS || !canvas.contains(middle)
        {
            continue;
        }
        let letters = (size.x * NAME_SHARE).clamp(SMALLEST_NAME, LARGEST_NAME);
        let font = theme::strong_font(&style, letters);
        let galley = painter.layout_no_wrap(district.name.clone(), font, Color32::PLACEHOLDER);
        let area = Align2::CENTER_CENTER.anchor_size(middle, galley.size());
        let is_free = !taken.iter().any(|other| return other.intersects(area.expand(NAME_ROOM)));
        if galley.size().x > size.x * NAME_OVERHANG || !is_free
        {
            continue;
        }
        taken.push(area);
        for (right, down) in [(-1.3, 0.0), (1.3, 0.0), (0.0, -1.3), (0.0, 1.3), (1.0, 1.0), (-1.0, 1.0)]
        {
            painter.galley(pos2(area.left() + right, area.top() + down), galley.clone(), HALO);
        }
        painter.galley(area.min, galley, NAME_COLOR);
    }
}

/// Text on a dark plate.
pub(super) fn note(painter: &egui::Painter, position: Pos2, anchor: Align2, text: &str) -> Rect
{
    let galley = painter.layout(text.to_string(), FontId::proportional(13.0), PLATE_TEXT, painter.clip_rect().width() * 0.6);
    let area = anchor.anchor_size(position, vec2(galley.size().x + 20.0, galley.size().y + 11.0));
    painter.rect(area, 7.0, PLATE, Stroke::new(1.0_f32, PLATE_EDGE), egui::StrokeKind::Inside);
    painter.galley(pos2(area.left() + 10.0, area.top() + 5.5), galley, PLATE_TEXT);
    return area;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

    fn district(name: &str, middle: Pos2, width: f32) -> DistrictLabel
    {
        return DistrictLabel { name: name.to_string(), middle, size: vec2(width, width) };
    }

    /// The names that are written when the picture lies at `placed`.
    fn written(districts: &[DistrictLabel], placed: Rect) -> Vec<String>
    {
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), SCREEN);
            draw_district_names(&painter, districts, placed);
        });
        let mut names: Vec<String> = Vec::new();
        for shape in &output.shapes
        {
            if let egui::Shape::Text(text) = &shape.shape
                && !names.iter().any(|name| return name == text.galley.text())
            {
                names.push(text.galley.text().to_string());
            }
        }
        return names;
    }

    #[test]
    fn close_up_the_parts_of_a_town_are_named_and_from_afar_the_town()
    {
        let districts =
            [district("Town", pos2(0.5, 0.5), 0.6), district("Market", pos2(0.45, 0.5), 0.05), district("Dock", pos2(0.55, 0.5), 0.05)];
        assert_eq!(written(&districts, SCREEN), ["Town"]);
        let near = Rect::from_center_size(SCREEN.center(), SCREEN.size() * 3.0);
        assert_eq!(written(&districts, near), ["Market", "Dock"]);
    }
}
