use super::*;
use super::super::super::super::san_andreas_mod_ui::sample_map;

const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 400.0) };

/// Draw one frame of the map filling the screen, with these events.
fn frame(
    context: &egui::Context,
    panel: &mut MapPanelState,
    map: &ShownMap,
    events: Vec<egui::Event>,
) -> Option<MapAction>
{
    let input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
    let mut action = None;
    let _ = context.run(input, |context| {
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
            action = map_canvas(ui, panel, map);
        });
    });
    return action;
}

fn press(position: Pos2, pressed: bool) -> egui::Event
{
    return egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
}

fn click(
    context: &egui::Context,
    panel: &mut MapPanelState,
    map: &ShownMap,
    position: Pos2,
) -> Option<MapAction>
{
    // The first frame lets egui know where the map is before the pointer acts.
    frame(context, panel, map, vec![egui::Event::PointerMoved(position)]);
    frame(context, panel, map, vec![press(position, true)]);
    return frame(context, panel, map, vec![press(position, false)]);
}

#[test]
fn clicking_a_marker_selects_it_and_clicking_the_sea_deselects()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    // The sample's second marker lies at three quarters across, one quarter down.
    let action = click(&context, &mut panel, &map, pos2(300.0, 100.0));
    assert!(matches!(action, Some(MapAction::Select(1))));
    let action = click(&context, &mut panel, &map, pos2(20.0, 390.0));
    assert!(matches!(action, Some(MapAction::Deselect)));
}

#[test]
fn a_hidden_marker_cannot_be_clicked()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.hidden_categories.insert("tags".to_string());
    let action = click(&context, &mut panel, &map, pos2(300.0, 100.0));
    assert!(matches!(action, Some(MapAction::Deselect)));
}

#[test]
fn a_click_while_calibrating_says_where_on_the_picture_it_was()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.calibrating = true;
    let action = click(&context, &mut panel, &map, pos2(100.0, 300.0));
    let Some(MapAction::PlaceSelected(point)) = action else
    {
        panic!("the click places the selected marker");
    };
    assert!((point - pos2(0.25, 0.75)).length() < 0.001, "{point:?}");
}

#[test]
fn dragging_moves_the_map_and_selects_nothing()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.camera.zoom = 4.0;
    let start = pos2(200.0, 200.0);
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(start)]);
    frame(&context, &mut panel, &map, vec![press(start, true)]);
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(start + vec2(80.0, 0.0))]);
    let action = frame(&context, &mut panel, &map, vec![press(start + vec2(80.0, 0.0), false)]);
    assert!(action.is_none(), "a drag is no click");
    assert!(panel.camera.center.x < 0.5, "{:?}", panel.camera);
}
