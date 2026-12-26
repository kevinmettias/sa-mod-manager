use super::*;
use eframe::egui::{Rect, pos2};
use super::super::super::super::san_andreas_mod_ui::sample_map;

/// The room the Map tab has in the smallest window, 640 by 480.
const LOW: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(290.0, 230.0) };

/// Where the parts of the sidebar were drawn.
struct Drawn
{
    bottom: f32,
    list_title_bottom: f32,
    controls: Rect,
}

/// The sidebar in the room of `room`, once nothing moves any more.
fn drawn(panel: &mut MapPanelState, room: Rect) -> Drawn
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut bottom = 0.0;
    let mut list_title_bottom = 0.0;
    // The controls slide open over a few frames.
    for frame in 0u8..30
    {
        let input = egui::RawInput {
            screen_rect: Some(room),
            time: Some(f64::from(frame) * 0.1),
            ..Default::default()
        };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                map_sidebar(ui, panel, &map, Path::new("X:/no-such-game"));
                bottom = ui.min_rect().bottom();
            });
        });
        for shape in &output.shapes
        {
            if let egui::Shape::Text(text) = &shape.shape
                && text.galley.text().starts_with("Markers (")
            {
                list_title_bottom = text.visual_bounding_rect().bottom();
            }
        }
    }
    let controls = egui::containers::panel::PanelState::load(&context, egui::Id::new(CONTROLS_PANEL))
        .expect("the controls were drawn");
    return Drawn { bottom, list_title_bottom, controls: controls.rect };
}

#[test]
fn the_sidebar_stays_inside_a_low_window()
{
    let mut panel = MapPanelState::default();
    for is_open in [false, true]
    {
        panel.calibrating = is_open;
        let drawn = drawn(&mut panel, LOW);
        assert!(drawn.bottom <= LOW.height() + 0.5, "open {is_open}: {}", drawn.bottom);
        // A marker is picked in the list, so it keeps some of its lines.
        let list = drawn.controls.top() - drawn.list_title_bottom;
        assert!(drawn.list_title_bottom > 0.0 && list > ROW_HEIGHT, "open {is_open}: {list}");
    }
}

#[test]
fn the_controls_at_the_bottom_grow_when_they_are_opened()
{
    for room in [LOW, Rect { min: pos2(0.0, 0.0), max: pos2(290.0, 700.0) }]
    {
        let mut panel = MapPanelState::default();
        let closed = drawn(&mut panel, room).controls.height();
        panel.calibrating = true;
        let open = drawn(&mut panel, room).controls.height();
        assert!(open > closed + 2.0 * ROW_HEIGHT, "{room:?}: {closed} closed, {open} open");
    }
}
