use super::*;
use super::super::view_controls::OVERLAY_MARGIN;
use super::super::super::icons::ICON_BUTTON_SIDE;
use crate::capabilities::world_map::satellite::SatelliteSource;
use crate::capabilities::world_map::useful_places::{UsefulPlace, UsefulPlaces, UsefulPlacesSpec};
use super::super::super::super::window::{DistrictLabel, SessionView, sample_map, sample_sessions};

const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 400.0) };

#[test]
fn close_zoom_visits_only_the_screen_and_its_edges()
{
    let axis = egui::Rangef::new(-98_304.0, 98_304.0);
    let visible = visible_tiles(axis, SCREEN.x_range(), 524_288);
    assert!(visible.contains(&514) && visible.contains(&516));
    assert!(visible.len() <= 6, "a small viewport on a thousand-column map");
    let placed = egui::Rangef::new(-510.0, 511.0);
    assert_eq!(visible_tiles(placed, egui::Rangef::new(0.0, 510.0), 1021), 0..3, "touching both seams");
    assert_eq!(visible_tiles(placed, placed, 1021), 0..3, "include the one-pixel final tile");
}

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
fn the_sessions_open_with_their_button_and_go_with_the_keys()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    panel.map = Some(std::sync::Arc::new(sample_map()));
    let button = pos2(ControlPlates::on(SCREEN, &map).beside_upper_left().x - 20.0, OVERLAY_MARGIN + 10.0);
    assert!(click(&context, &mut panel, &map, button).is_none(), "the button takes the click");
    panel.take_sessions(&sample_sessions(), (false, None));
    let shown = |panel: &MapPanelState| return panel.session.as_ref().and_then(SessionView::at);
    assert_eq!(shown(&panel), Some(2));
    frame(&context, &mut panel, &map, vec![key(egui::Key::PageUp), key(egui::Key::PageUp)]);
    assert_eq!(shown(&panel), Some(1), "one press, one step");
    frame(&context, &mut panel, &map, vec![key(egui::Key::PageDown)]);
    assert_eq!(shown(&panel), Some(2));
    panel.selected = map.model.markers.first().map(MarkerKey::of);
    assert!(matches!(frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]), Some(MapAction::Deselect)), "the card of a place first");
    panel.selected = None;
    assert!(frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]).is_none());
    assert!(panel.session.is_none());
    frame(&context, &mut panel, &map, vec![key(egui::Key::S)]);
    assert!(panel.session.is_some());
}

/// The sample map of a game whose world can be shown.
fn map_with_a_world() -> ShownMap
{
    let mut map = sample_map();
    let transform = map.model.layout.transform.clone();
    map.model.layout.satellite = Some(SatelliteSource { codec: "demo.world".to_string(), transform });
    return map;
}

#[test]
fn the_ground_changes_with_the_picture_in_the_corner_and_with_its_key()
{
    let context = egui::Context::default();
    assert!(ControlPlates::on(SCREEN, &sample_map()).ground.is_none(), "this game has no world to show");
    let map = map_with_a_world();
    let mut panel = MapPanelState::default();
    panel.map = Some(std::sync::Arc::new(map_with_a_world()));
    let plate = ControlPlates::on(SCREEN, &map).ground.expect("this one has");
    for is_wanted in [true, false]
    {
        assert!(click(&context, &mut panel, &map, plate.center()).is_none(), "the button takes the click");
        assert_eq!(panel.satellite.is_wanted, is_wanted);
    }
    frame(&context, &mut panel, &map, vec![key(egui::Key::V)]);
    assert!(panel.satellite.is_wanted);
    let mut without = MapPanelState::default();
    without.map = Some(std::sync::Arc::new(sample_map()));
    frame(&context, &mut without, &sample_map(), vec![key(egui::Key::V)]);
    assert!(!without.satellite.is_wanted);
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
    panel.uncover(&map, SCREEN, (card, SCREEN.bottom()));
    return panel.camera.placed(SCREEN, PICTURE).lerp_inside(SECOND_MARKER.to_vec2());
}

#[test]
fn on_a_route_the_whole_way_to_the_stop_is_shown_beside_its_card()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    let second = map.model.markers.get(1).expect("the sample has markers");
    let start = map.world_at(pos2(0.6, 0.6)).expect("a place on the map");
    panel.plan_route(&map, start);
    panel.go_there(&map, &MarkerKey::of(second));
    let (card, floor) = (Rect::from_min_max(pos2(220.0, 10.0), pos2(390.0, 300.0)), 340.0);
    panel.uncover(&map, SCREEN, (card, floor));
    let placed = panel.camera.placed(SCREEN, PICTURE);
    for place in [pos2(0.6, 0.6), SECOND_MARKER]
    {
        let seen = placed.lerp_inside(place.to_vec2());
        assert!(SCREEN.contains(seen) && seen.x < card.left() && seen.y < floor, "{place:?} is at {seen:?}");
    }
    let before = panel.camera;
    panel.uncover(&map, SCREEN, (card, floor));
    assert_eq!(panel.camera, before, "the map is the user's to move after that");
}

/// Where the second marker and these places are on the screen once the places that serve
/// it were asked for, with its card there.
fn shown_with_what_serves(near: &[Pos2], card: Rect) -> Vec<Pos2>
{
    let context = egui::Context::default();
    let mut map = sample_map();
    let second = map.model.markers.get(1).expect("the sample has markers").clone();
    let its_own = format!("{}/{}", second.category, second.item_id);
    let place = |at: Pos2, items: &str| {
        return UsefulPlace::at(map.world_at(at).expect("a place on the map"), Some(items.to_string()));
    };
    let mut places: Vec<UsefulPlace> = near.iter().map(|at| return place(*at, &its_own)).collect();
    // What serves another item is not asked for.
    places.push(place(pos2(0.01, 0.99), "other/item"));
    let spec = UsefulPlacesSpec { name: "Cars".to_string(), items: vec!["*".to_string()], codec: Some("demo.cars".to_string()), own: Vec::new(), named: Vec::new(), listed_under: None, symbol: None, only_with: None, note: None };
    Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map").useful_places = vec![UsefulPlaces { spec, places }];
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    panel.look_at(&map, &second);
    panel.go_to_serving(0);
    panel.uncover(&map, SCREEN, (card, SCREEN.bottom()));
    let placed = panel.camera.placed(SCREEN, PICTURE);
    return near.iter().chain([&SECOND_MARKER]).map(|at| return placed.lerp_inside(at.to_vec2())).collect();
}

#[test]
fn the_places_that_serve_an_item_come_into_view_beside_its_card()
{
    let card = Rect::from_min_max(pos2(220.0, 10.0), pos2(390.0, 300.0));
    let beside = shown_with_what_serves(&[pos2(0.5, 0.1), pos2(0.6, 0.4)], card);
    assert!(beside.iter().all(|at| return SCREEN.contains(*at) && at.x < card.left()), "{beside:?}");
}

#[test]
fn places_too_far_apart_for_the_room_beside_the_card_are_shown_on_the_whole_map()
{
    let far = [pos2(0.05, 0.05), pos2(0.9, 0.8)];
    for card in [Rect::from_min_max(pos2(220.0, 10.0), pos2(390.0, 300.0)), SCREEN.shrink(5.0)]
    {
        let shown = shown_with_what_serves(&far, card);
        assert!(shown.iter().all(|at| return SCREEN.contains(*at)), "{shown:?}");
    }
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

/// The sample with the name of a harbour a little below its middle.
fn map_with_a_harbour() -> ShownMap
{
    let mut map = sample_map();
    let label = DistrictLabel { name: "Harbour".to_string(), middle: pos2(0.4, 0.62), size: vec2(0.24, 0.1), is_region: false };
    map.districts = std::sync::Arc::new(vec![label]);
    return map;
}

#[test]
fn clicking_a_name_shows_its_boundary_and_clicking_it_again_takes_it_away()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    let name = on_screen(&context, &mut panel, &map, pos2(0.4, 0.62));
    let camera = panel.camera;
    let Some(MapAction::Outline(outlined)) = click(&context, &mut panel, &map, name) else
    {
        panic!("the click means the name");
    };
    panel.outline(outlined.clone());
    frame(&context, &mut panel, &map, Vec::new());
    let shown = panel.outlined.first().expect("its boundary is shown");
    assert_eq!((shown.name.as_str(), panel.camera), ("Harbour", camera), "all of it is in sight already");

    panel.outline(outlined);
    frame(&context, &mut panel, &map, Vec::new());
    assert!(panel.outlined.is_empty());
}

#[test]
fn from_afar_the_shades_of_the_districts_stand_for_the_markers()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    let marker = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    frame(&context, &mut panel, &map, vec![key(egui::Key::D)]);
    assert!(!panel.shares_shown, "nothing is shaded on a map that is still read");
    panel.map = Some(std::sync::Arc::new(map_with_a_harbour()));
    panel.open_last_session(0);
    frame(&context, &mut panel, &map, vec![key(egui::Key::D)]);
    assert!(panel.shares_shown && panel.session.is_none(), "the map is about one of the two");
    for _ in 0..30
    {
        frame(&context, &mut panel, &map, Vec::new());
    }
    assert!(panel.marks_seen <= 0.0);
    assert!(!matches!(click(&context, &mut panel, &map, marker), Some(MapAction::Select(_))), "nobody clicks what is not seen");
    let button = pos2(ControlPlates::on(SCREEN, &map).beside_upper_left().x - 20.0 - ICON_BUTTON_SIDE, OVERLAY_MARGIN + 10.0);
    for is_shown in [false, true]
    {
        click(&context, &mut panel, &map, button);
        assert_eq!(panel.shares_shown, is_shown);
    }
    frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]);
    assert!(!panel.shares_shown);
}

#[test]
fn while_the_land_is_measured_a_click_on_the_ground_picks_it()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    panel.map = Some(std::sync::Arc::new(map_with_a_harbour()));
    panel.shares_shown = true;
    frame(&context, &mut panel, &map, vec![key(egui::Key::A)]);
    assert!(panel.land_shown && !panel.shares_shown, "the map is about one thing at a time");
    let marker = on_screen(&context, &mut panel, &map, map.place(map.model.markers.first().expect("it has one")).expect("it lies on the map"));
    assert!(!matches!(click(&context, &mut panel, &map, marker), Some(MapAction::Select(_))), "the click is for the ground");
    panel.pick_places(&map, ["Harbour"].into_iter());
    assert_eq!(panel.outlined.len(), 1);
    assert!(matches!(frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]), Some(MapAction::Deselect)), "first what is picked");
    panel.outlined.clear();
    frame(&context, &mut panel, &map, vec![key(egui::Key::Escape)]);
    assert!(!panel.land_shown);
}

#[test]
fn the_land_moves_beside_its_card_and_back_unless_somebody_moved_the_map()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    let before = panel.camera;
    let open = |panel: &mut MapPanelState| {
        panel.turn_land();
        frame(&context, panel, &map, Vec::new());
        assert_eq!(panel.camera, before, "nobody knows yet where the card ends");
        panel.changes_beside = Some(SCREEN.left() + 150.0);
        frame(&context, panel, &map, Vec::new());
    };
    open(&mut panel);
    let middle = panel.camera.placed(SCREEN, PICTURE).lerp_inside(map.land().center().to_vec2());
    assert!((middle.x - 275.0).abs() < 1.0, "{middle:?} is not the middle of what the card leaves");
    panel.turn_land();
    assert_eq!((panel.camera.zoom, panel.camera.center), (before.zoom, before.center));
    panel.camera = before;
    open(&mut panel);
    panel.camera.zoom *= 2.0;
    let own = panel.camera;
    panel.turn_land();
    assert_eq!(panel.camera, own);
    // With the list there is no card, and the map goes back to where it was.
    panel.camera = before;
    open(&mut panel);
    assert_ne!(panel.camera.center, before.center);
    panel.land_is_beside_the_map();
    frame(&context, &mut panel, &map, Vec::new());
    assert_eq!((panel.camera.zoom, panel.camera.center), (before.zoom, before.center));
}

#[test]
fn a_boundary_that_is_partly_out_of_sight_is_brought_into_view()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    panel.camera.zoom = 6.0;
    panel.camera.center = pos2(0.4, 0.62);
    panel.outline("Harbour".to_string());
    frame(&context, &mut panel, &map, Vec::new());
    let placed = panel.camera.placed(SCREEN, PICTURE);
    let part = panel.outlined.first().expect("its boundary is shown").part();
    let seen = Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
    assert!(SCREEN.contains_rect(seen), "{seen:?}");
}

#[test]
fn a_name_is_not_clicked_while_a_marker_is_placed_or_when_it_is_hidden()
{
    let context = egui::Context::default();
    let map = map_with_a_harbour();
    let mut panel = MapPanelState::default();
    let name = on_screen(&context, &mut panel, &map, pos2(0.4, 0.62));
    panel.calibrating = true;
    assert!(matches!(click(&context, &mut panel, &map, name), Some(MapAction::PlaceSelected(_))));
    panel.calibrating = false;
    panel.names_hidden = true;
    assert!(matches!(click(&context, &mut panel, &map, name), Some(MapAction::Deselect)));
}

/// Click there with Ctrl held.
fn pick(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, position: Pos2) -> Option<MapAction>
{
    let mut action = None;
    for events in [vec![egui::Event::PointerMoved(position)], vec![press(position, true)], vec![press(position, false)]]
    {
        let input = egui::RawInput { screen_rect: Some(SCREEN), events, modifiers: egui::Modifiers::COMMAND, ..Default::default() };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| action = map_canvas(ui, panel, map));
        });
    }
    return action;
}

#[test]
fn a_name_clicked_with_ctrl_is_shown_beside_the_others_until_it_is_clicked_again()
{
    let context = egui::Context::default();
    let mut map = sample_map();
    let named = |name: &str, middle: Pos2| return DistrictLabel { name: name.to_string(), middle, size: vec2(0.24, 0.1), is_region: false };
    map.districts = std::sync::Arc::new(vec![named("Harbour", pos2(0.4, 0.62)), named("Market", pos2(0.6, 0.4))]);
    for (marker, area) in map.model.markers.iter_mut().zip(["Harbour", "Market"])
    {
        marker.area = Some(area.to_string());
    }
    let mut panel = MapPanelState::default();
    let harbour = on_screen(&context, &mut panel, &map, pos2(0.4, 0.62));
    let market = on_screen(&context, &mut panel, &map, pos2(0.6, 0.4));
    for (place, shown) in [(harbour, vec!["Harbour"]), (market, vec!["Harbour", "Market"]), (harbour, vec!["Market"])]
    {
        let Some(MapAction::OutlineToo(name)) = pick(&context, &mut panel, &map, place) else
        {
            panic!("the click picks the name at {place:?}");
        };
        panel.outline_too(&map, &name);
        assert_eq!(panel.outlined.iter().map(|area| return area.name.as_str()).collect::<Vec<_>>(), shown);
    }
    // Without Ctrl it is the only one, however many were shown.
    panel.outline_too(&map, "Harbour");
    panel.outline("Harbour".to_string());
    frame(&context, &mut panel, &map, Vec::new());
    assert_eq!(panel.outlined.len(), 1);
}

#[test]
fn with_ctrl_held_a_marker_is_not_selected()
{
    let context = egui::Context::default();
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let marker = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    assert!(pick(&context, &mut panel, &map, marker).is_none(), "nothing there has a name");
}

#[test]
fn resting_on_a_place_with_several_items_lets_one_be_picked()
{
    let context = egui::Context::default();
    let mut map = sample_map();
    let world = map.model.markers.get(1).expect("the sample has markers").world;
    map.model.markers.first_mut().expect("the sample has markers").world = world;
    let mut panel = MapPanelState::default();
    frame(&context, &mut panel, &map, Vec::new());
    (panel.camera.center, panel.camera.zoom) = (SECOND_MARKER, 4.0);
    for _ in 0..60
    {
        frame(&context, &mut panel, &map, Vec::new());
    }
    let place = on_screen(&context, &mut panel, &map, SECOND_MARKER);
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(place)]);
    // The first of two icons stands straight above the mark.
    let above = pos2(place.x, place.y - 40.0);
    assert!(!matches!(click(&context, &mut panel, &map, above), Some(MapAction::SelectAlone(_))), "no ring is open yet");
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(place)]);
    for _ in 0..60
    {
        frame(&context, &mut panel, &map, Vec::new());
    }
    assert!(matches!(click(&context, &mut panel, &map, above), Some(MapAction::SelectAlone(0))));
    assert!(matches!(click(&context, &mut panel, &map, place), Some(MapAction::Select(_))), "the mark still opens all of them");
}
