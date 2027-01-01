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


/// Avoid flashing a message when the visible tiles are already on disk.
const SHOW_AFTER: f64 = 0.16;
const READY_FOR: f64 = 1.4;

#[derive(Clone, Copy, Default)]
struct Loading
{
    started: Option<f64>,
    ready_until: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Detail
{
    Opening(Option<f32>),
    Painting(usize, usize),
    Ready,
    Failed,
}

impl Loading
{
    fn update(&mut self, now: f64, loading: Option<Detail>) -> Option<Detail>
    {
        if let Some(detail) = loading
        {
            self.ready_until = None;
            let since = *self.started.get_or_insert(now);
            return (detail == Detail::Failed || now - since >= SHOW_AFTER).then_some(detail);
        }
        if self.started.take().is_some_and(|since| return now - since >= SHOW_AFTER)
        {
            self.ready_until = Some(now + READY_FOR);
        }
        return self.ready_until.filter(|until| return now < *until).map(|_| return Detail::Ready);
    }
}

/// Only the main map counts. Panning away from a slow tile or seeing a
/// finished minimap must not change whether this view is sharp.
pub(super) fn satellite_status(ui: &egui::Ui, panel: &MapPanelState, plate: Rect, [ready, total]: [usize; 2])
{
    let id = ui.id().with("satellite_loading");
    let satellite = &panel.satellite;
    if !satellite.is_wanted
    {
        ui.ctx().data_mut(|data| data.remove::<Loading>(id));
        return;
    }
    let loading = if satellite.failure().is_some() || satellite.picture().is_some_and(|picture| return picture.detail_failed())
    {
        Some(Detail::Failed)
    }
    else if satellite.is_coming() || satellite.picture().is_none()
    {
        Some(Detail::Opening(satellite.share_painted()))
    }
    else
    {
        (ready < total).then_some(Detail::Painting(ready, total))
    };
    let now = ui.input(|input| return input.time);
    let status = ui.ctx().data_mut(|data| return data.get_temp_mut_or_default::<Loading>(id).update(now, loading));
    if loading.is_some() && status != Some(Detail::Failed)
    {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let Some(status) = status else
    {
        return;
    };
    let label = match status
    {
        Detail::Opening(Some(share)) => format!("Building satellite map  {:.0}%", (share * 100.0).min(99.0)),
        Detail::Opening(None) => "Opening satellite map".to_string(),
        Detail::Painting(done, count) => format!("Loading detail  {done}/{count}"),
        Detail::Ready => "Detail loaded".to_string(),
        Detail::Failed => "Satellite detail unavailable".to_string(),
    };
    let palette = colors(ui);
    let painter = ui.painter();
    let font = theme::strong_font(ui.style(), theme::SMALL_SIZE);
    let text = painter.layout_no_wrap(label, font, palette.text);
    let size = egui::vec2(text.size().x + 44.0, 32.0);
    let right = plate.left() - 9.0;
    let area = Rect::from_center_size(pos2(right - size.x * 0.5, plate.center().y), size);
    let corner = CornerRadius::same(theme::CARD_CORNER);
    painter.add(ui.visuals().popup_shadow.as_shape(area, corner));
    painter.rect(area, corner, palette.surface, Stroke::new(1.0, palette.line), StrokeKind::Inside);
    let middle = pos2(area.left() + 16.0, area.center().y);
    match status
    {
        Detail::Failed => Icon::Warning.paint(painter, middle, 16.0, palette.warning),
        Detail::Ready =>
        {
            Icon::Check.paint(painter, middle, 17.0, palette.accent);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        _ =>
        {
            let start = if ui.style().animation_time > 0.0 { now.fract() as f32 * TAU } else { 0.0 };
            let points = (0..=24_u8).map(|i| {
                let (sine, cosine) = (start + TAU * f32::from(i) / 32.0).sin_cos();
                return pos2(middle.x + cosine * 6.0, middle.y + sine * 6.0);
            });
            painter.circle_stroke(middle, 6.0, Stroke::new(2.0, palette.line));
            painter.add(Shape::line(points.collect(), Stroke::new(2.0, palette.accent)));
        }
    }
    painter.galley(pos2(area.left() + 31.0, middle.y - text.size().y * 0.5), text, palette.text);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn detail_tracks_the_current_view_until_ready_then_clears()
    {
        let mut state = Loading::default();
        assert_eq!(state.update(0.0, Some(Detail::Opening(None))), None);
        assert_eq!(state.update(0.3, Some(Detail::Painting(0, 3))), Some(Detail::Painting(0, 3)));
        assert_eq!(state.update(0.4, Some(Detail::Painting(5, 7))), Some(Detail::Painting(5, 7)));
        assert_eq!(state.update(0.6, None), Some(Detail::Ready));
        assert_eq!(state.update(2.1, None), None);
        assert_eq!(state.update(2.2, Some(Detail::Painting(0, 1))), None);
        assert_eq!(state.update(2.25, None), None, "no flash on a cache hit");
        assert_eq!(state.update(2.4, Some(Detail::Failed)), Some(Detail::Failed));
    }
}
