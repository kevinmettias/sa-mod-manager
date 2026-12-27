use super::*;
use super::super::super::super::window::sample_map;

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

/// The sample's picture is a square.
const PICTURE: Vec2 = vec2(200.0, 200.0);

/// The sample's second marker lies at three quarters across, one quarter down.
const SECOND_MARKER: Pos2 = pos2(0.75, 0.25);

/// Where a point of the picture is on the screen, once the map has opened.
fn on_screen(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, point: Pos2) -> Pos2
{
    frame(context, panel, map, Vec::new());
    return panel.camera.placed(SCREEN, PICTURE).lerp_inside(point.to_vec2());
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
    let marker = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    let action = click(&context, &mut panel, &map, marker);
    assert!(matches!(action, Some(MapAction::Select(1))));
    let sea = on_screen(&context, &mut panel, &map, pos2(0.4, 0.6));
    let action = click(&context, &mut panel, &map, sea);
    assert!(matches!(action, Some(MapAction::Deselect)));
}

#[test]
fn a_hidden_marker_cannot_be_clicked()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.hidden_categories.insert("tags".to_string());
    let marker = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    let action = click(&context, &mut panel, &map, marker);
    assert!(matches!(action, Some(MapAction::Deselect)));
}

#[test]
fn a_click_while_calibrating_says_where_on_the_picture_it_was()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.calibrating = true;
    let place = on_screen(&context, &mut panel, &map, pos2(0.4, 0.6));
    let action = click(&context, &mut panel, &map, place);
    let Some(MapAction::PlaceSelected(point)) = action else
    {
        panic!("the click places the selected marker");
    };
    assert!((point - pos2(0.4, 0.6)).length() < 0.001, "{point:?}");
}

#[test]
fn the_map_opens_on_its_land_and_goes_back_there()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    assert!(SCREEN.contains(on_screen(&context, &mut panel, &map, SECOND_MARKER)));
    let opened = panel.camera;
    assert!(opened.zoom > 1.5 && panel.is_home(), "the empty rim of the picture is left out: {opened:?}");

    frame(&context, &mut panel, &map, vec![key(egui::Key::Plus)]);
    assert!(!panel.is_home());
    let moved = panel.camera;
    frame(&context, &mut panel, &map, Vec::new());
    assert_eq!(panel.camera, moved, "it stays where it was moved to");

    frame(&context, &mut panel, &map, vec![key(egui::Key::Num0)]);
    assert_eq!(panel.camera, opened);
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

fn key(key: egui::Key) -> egui::Event
{
    return egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
}

#[test]
fn the_keys_belong_to_the_map_unless_something_lies_over_it()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    let action = frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]);
    assert!(matches!(action, Some(MapAction::Deselect)));
    let action = frame(&context, &mut panel, &map, vec![key(egui::Key::N)]);
    assert!(action.is_none(), "there is no route to go along");
    frame(&context, &mut panel, &map, vec![key(egui::Key::Plus)]);
    let zoomed = panel.camera.zoom;
    assert!(zoomed > 1.0);

    panel.is_covered = true;
    let action = frame(&context, &mut panel, &map, vec![key(egui::Key::Escape), key(egui::Key::Plus)]);
    assert!(action.is_none());
    assert!((panel.camera.zoom - zoomed).abs() < f32::EPSILON);
}

#[test]
fn the_list_folds_away_and_comes_back_for_a_search()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let corner = pos2(OVERLAY_MARGIN + 5.0, OVERLAY_MARGIN + 5.0);
    assert!(click(&context, &mut panel, &map, corner).is_none(), "the button takes the click");
    assert!(panel.list_folded);
    frame(&context, &mut panel, &map, vec![key(egui::Key::L)]);
    assert!(!panel.list_folded);
    frame(&context, &mut panel, &map, vec![key(egui::Key::L)]);
    let search = egui::Event::Key {
        key: egui::Key::F,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    frame(&context, &mut panel, &map, vec![search]);
    assert!(!panel.list_folded, "the search field is in the list");
}

#[test]
fn enter_in_the_search_brings_every_hit_into_view()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.search = map.model.markers.get(1).expect("a second marker").item_name.clone();
    panel.fit_wanted = true;
    frame(&context, &mut panel, &map, Vec::new());
    assert!(!panel.fit_wanted);
    assert!(panel.camera.zoom > 1.0);
    assert!((panel.camera.center - SECOND_MARKER).length() < 0.001, "{:?}", panel.camera);
}

#[test]
fn a_right_click_opens_the_menu_of_that_place_and_selects_nothing()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let place = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    let press = |pressed: bool| {
        let button = egui::PointerButton::Secondary;
        return egui::Event::PointerButton { pos: place, button, pressed, modifiers: egui::Modifiers::NONE };
    };
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(place)]);
    frame(&context, &mut panel, &map, vec![press(true)]);
    let action = frame(&context, &mut panel, &map, vec![press(false)]);
    assert!(action.is_none());
    let [world_x, world_y] = map.model.markers.get(1).and_then(|marker| return marker.world).expect("its place");
    let [x, y] = panel.menu_place.expect("the menu knows the place");
    assert!((x - world_x).abs() < 0.01 && (y - world_y).abs() < 0.01, "{x}, {y}");
}

/// Where the second marker is on the screen once its card has opened there.
fn beside_card(card: Rect) -> Pos2
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    panel.look_at(&map, map.model.markers.get(1).expect("the sample has markers"));
    panel.uncover(&map, SCREEN, card);
    return panel.camera.placed(SCREEN, PICTURE).lerp_inside(SECOND_MARKER.to_vec2());
}

#[test]
fn a_place_moves_out_from_under_its_card()
{
    let at_the_right = Rect::from_min_max(pos2(180.0, 10.0), pos2(390.0, 300.0));
    let place = beside_card(at_the_right);
    assert!(place.x > SCREEN.left() && place.x < at_the_right.left(), "{place:?} is not beside the card");
    let nearly_all = Rect::from_min_max(pos2(40.0, 10.0), pos2(390.0, 280.0));
    let place = beside_card(nearly_all);
    assert!(place.y > nearly_all.bottom() && place.y < SCREEN.bottom(), "{place:?} is not below the card");
}

#[test]
fn a_card_that_covers_nothing_leaves_the_map_where_it_is()
{
    let aside = Rect::from_min_max(pos2(300.0, 10.0), pos2(390.0, 100.0));
    assert!(beside_card(aside).distance(SCREEN.center()) < 0.5);
}
