//! The small picture in the corner that changes the ground of the map: from the map to the
//! game's own world seen from above, and back. It shows what a click brings, around the
//! place that is in the middle now.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2};
use eframe::epaint::RectShape;

use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, ShownMap};

/// The side of the picture.
pub(super) const SIDE: f32 = 60.0;
/// The picture is so many times as large as the part of it that is seen.
const LARGER: f32 = 3.6;
const EDGE: f32 = 2.0;
/// How much of its height the shade behind the word takes.
const SHADE: f32 = 0.46;
const SHADE_COLOR: Color32 = Color32::from_black_alpha(190);
/// Over a picture that stands in for one that is not there yet.
const NOT_YET: Color32 = Color32::from_rgba_premultiplied(8, 20, 30, 150);
const INK: Color32 = Color32::from_gray(245);

pub(super) fn ground_switch(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, plate: Rect, [middle_x, middle_y]: [f32; 2])
{
    let is_wanted = panel.satellite.is_wanted;
    let share = panel.satellite.share_painted().filter(|_| return is_wanted);
    let is_coming = is_wanted && panel.satellite.is_coming();
    let name = if is_wanted { "Map" } else { "Satellite" };
    let now = match (share, panel.satellite.failure())
    {
        (_, Some(reason)) => Some(format!("There is none: {reason}")),
        (Some(share), None) => Some(format!("It is painted for the first time, {:.0}% of it is there. A click stops that.", share * 100.0)),
        (None, None) if is_coming => Some("It is opened.".to_string()),
        (None, None) => None,
    };
    let response = ui.interact(plate, ui.id().with("map_ground_switch"), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_wanted, "Satellite view"));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(match now
    {
        Some(now) => hints::map::SATELLITE.now(now),
        None => (&hints::map::SATELLITE).into(),
    });
    if response.clicked()
    {
        // From the world in three dimensions either of the two is a step back to a map.
        if panel.flight.is_wanted
        {
            panel.flight.turn();
        }
        else
        {
            panel.satellite.turn();
        }
    }

    let presence = ui.ctx().animate_bool(response.id.with("near"), response.hovered() || response.has_focus());
    let corner = CornerRadius::same(theme::CARD_CORNER);
    let painter = ui.painter();
    painter.add(ui.visuals().popup_shadow.as_shape(plate, corner));
    let own = map.picture.as_ref();
    let offered = if is_wanted { own } else { panel.satellite.picture().or(own) };
    let is_stand_in = !is_wanted && panel.satellite.picture().is_none();
    if let Some(texture) = offered.and_then(|picture| return panel.ground_thumbnails.texture(ui.ctx(), picture))
    {
        let part = 1.0 / (LARGER + 0.4 * presence);
        // At the rim of the picture the middle is not in the middle.
        let corner_of = |at: f32| return (at - part / 2.0).clamp(0.0, 1.0 - part);
        let from = pos2(corner_of(middle_x), corner_of(middle_y));
        painter.add(RectShape::filled(plate, corner, Color32::WHITE).with_texture(texture, Rect::from_min_size(from, Vec2::splat(part))));
    }
    else
    {
        painter.rect_filled(plate, corner, colors(ui).sunken);
    }
    if is_stand_in || is_coming
    {
        painter.rect_filled(plate, corner, NOT_YET);
    }
    draw_shade(painter, plate);
    let above = pos2(plate.center().x, plate.center().y - 7.0);
    if is_coming
    {
        draw_share(painter, above, share.unwrap_or_default(), colors(ui).accent);
    }
    else if panel.satellite.failure().is_some()
    {
        Icon::Warning.paint(painter, above, 20.0, colors(ui).warning);
    }
    else if is_stand_in
    {
        Icon::Globe.paint(painter, above, 24.0, INK);
    }
    let word = if is_coming { share.map_or("\u{2026}".to_string(), |share| return format!("{:.0}%", share * 100.0)) } else { name.to_string() };
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    painter.text(pos2(plate.center().x, plate.bottom() - 5.0), egui::Align2::CENTER_BOTTOM, word, font, INK);
    let edge = if response.has_focus() { colors(ui).accent } else { colors(ui).surface.lerp_to_gamma(INK, presence) };
    painter.rect_stroke(plate, corner, Stroke::new(EDGE, edge), StrokeKind::Inside);
    painter.rect_stroke(plate, corner, Stroke::new(1.0_f32, colors(ui).line), StrokeKind::Outside);
}

/// Darker towards the bottom, where the word stands.
fn draw_shade(painter: &egui::Painter, plate: Rect)
{
    let from = pos2(plate.left() + EDGE, plate.bottom() - plate.height() * SHADE);
    let area = Rect::from_min_max(from, pos2(plate.right() - EDGE, plate.bottom() - EDGE));
    let mut mesh = Mesh::default();
    for (at, color) in [
        (area.left_top(), Color32::TRANSPARENT),
        (area.right_top(), Color32::TRANSPARENT),
        (area.right_bottom(), SHADE_COLOR),
        (area.left_bottom(), SHADE_COLOR),
    ]
    {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// A ring that closes while the world is painted.
fn draw_share(painter: &egui::Painter, middle: Pos2, share: f32, color: Color32)
{
    const RADIUS: f32 = 11.0;
    const STEPS: u8 = 40;
    painter.circle_stroke(middle, RADIUS, Stroke::new(3.0_f32, INK.gamma_multiply(0.25)));
    let points = (0..=STEPS).map(|step| {
        let angle = (f32::from(step) / f32::from(STEPS) * share.clamp(0.02, 1.0) - 0.25) * TAU;
        return pos2(middle.x + RADIUS * angle.cos(), middle.y + RADIUS * angle.sin());
    });
    painter.add(Shape::line(points.collect(), Stroke::new(3.0_f32, color)));
}
