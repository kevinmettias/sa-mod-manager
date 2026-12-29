use super::*;
use crate::capabilities::world_map::satellite::SatelliteSource;
use super::super::super::super::window::{Flight, Pose, sample_map};

const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 400.0) };
/// The sample's picture is a square, and its second marker lies at three quarters across, one
/// quarter down.
const PICTURE: Vec2 = vec2(200.0, 200.0);
const SECOND_MARKER: Pos2 = pos2(0.75, 0.25);

fn map_with_a_world() -> ShownMap
{
    let mut map = sample_map();
    let source = SatelliteSource { codec: "sample.world".to_string(), transform: map.model.layout.transform.clone() };
    map.model.layout.satellite = Some(source);
    return map;
}

fn panel_in_flight(pose: Pose) -> MapPanelState
{
    let mut panel = MapPanelState::default();
    panel.flight = Flight::over_a_plain(2000.0);
    panel.flight.wanted = pose;
    panel.flight.arrive();
    return panel;
}

fn frame(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, events: Vec<egui::Event>) -> Option<MapAction>
{
    let input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
    let mut action = None;
    let _ = context.run(input, |context| {
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
            action = flight_canvas(ui, panel, map);
        });
    });
    return action;
}

fn press(pos: Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event
{
    return egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::default() };
}

fn click(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, at: Pos2) -> Option<MapAction>
{
    frame(context, panel, map, vec![egui::Event::PointerMoved(at)]);
    frame(context, panel, map, vec![press(at, egui::PointerButton::Primary, true)]);
    return frame(context, panel, map, vec![press(at, egui::PointerButton::Primary, false)]);
}

fn drag(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, button: egui::PointerButton, [from, to]: [Pos2; 2])
{
    frame(context, panel, map, vec![egui::Event::PointerMoved(from)]);
    frame(context, panel, map, vec![press(from, button, true)]);
    frame(context, panel, map, vec![egui::Event::PointerMoved(to)]);
    frame(context, panel, map, vec![press(to, button, false)]);
}

/// Where a point of the map is on the screen when it is seen from straight above.
fn from_above(panel: &MapPanelState, point: Pos2) -> Pos2
{
    return panel.camera.placed(SCREEN, PICTURE).lerp_inside(point.to_vec2());
}

#[test]
fn from_straight_above_a_marker_is_where_the_map_has_it_and_a_click_selects_it()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose::default());
    frame(&context, &mut panel, &map, Vec::new());
    let marker = from_above(&panel, SECOND_MARKER);
    assert!(matches!(click(&context, &mut panel, &map, marker), Some(MapAction::Select(1))));
    assert!(matches!(click(&context, &mut panel, &map, pos2(200.0, 60.0)), Some(MapAction::Deselect)));
}

#[test]
fn turned_around_it_is_on_the_other_side()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose { heading: std::f32::consts::PI, tilt: 0.0 });
    frame(&context, &mut panel, &map, Vec::new());
    let marker = from_above(&panel, SECOND_MARKER);
    let across = SCREEN.center() + (SCREEN.center() - marker);
    assert!(matches!(click(&context, &mut panel, &map, across), Some(MapAction::Select(1))));
}

#[test]
fn a_drag_takes_the_ground_along_whichever_way_it_is_seen()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let (from, to) = (pos2(200.0, 200.0), pos2(200.0, 240.0));
    for (heading, is_north) in [(0.0, true), (std::f32::consts::PI, false)]
    {
        let mut panel = panel_in_flight(Pose { heading, tilt: 0.5 });
        panel.camera.zoom = 4.0;
        frame(&context, &mut panel, &map, Vec::new());
        let before = panel.camera.center;
        drag(&context, &mut panel, &map, egui::PointerButton::Primary, [from, to]);
        let went = panel.camera.center - before;
        assert!(went.x.abs() < 0.005 && went.y.abs() > 0.01, "{went:?}");
        assert_eq!(went.y < 0.0, is_north, "the ground was pulled down, so the camera goes ahead: {went:?}");
        assert_eq!(panel.flight.wanted, Pose { heading, tilt: 0.5 }, "it does not turn");
    }
}

#[test]
fn the_other_button_turns_and_leans_and_leaves_the_place()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose { heading: 0.0, tilt: 0.5 });
    frame(&context, &mut panel, &map, Vec::new());
    let before = panel.camera.center;
    drag(&context, &mut panel, &map, egui::PointerButton::Secondary, [pos2(200.0, 200.0), pos2(260.0, 170.0)]);
    assert!(panel.flight.wanted.heading > 0.1 && panel.flight.wanted.tilt > 0.55, "{:?}", panel.flight.wanted);
    assert_eq!(panel.camera.center, before);
    // The compass turns north up again, and leaves it leaning.
    let compass = compass_plate(&ControlPlates::on(SCREEN, &map)).center();
    click(&context, &mut panel, &map, compass);
    assert!(panel.flight.wanted.heading.abs() < 1e-6 && panel.flight.wanted.tilt > 0.55);
}

#[test]
fn a_key_brings_the_world_and_the_map_back()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose::default());
    panel.map = Some(std::sync::Arc::new(map_with_a_world()));
    let key = egui::Event::Key { key: egui::Key::T, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::default() };
    frame(&context, &mut panel, &map, vec![key]);
    assert!(!panel.flight.is_wanted);
}

#[test]
fn a_route_asks_for_its_start_here_too()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose::default());
    panel.start_asked = true;
    frame(&context, &mut panel, &map, Vec::new());
    let at = from_above(&panel, pos2(0.4, 0.6));
    let Some(MapAction::StartRouteAt(place)) = click(&context, &mut panel, &map, at) else
    {
        panic!("it starts there");
    };
    let point = map.place_of(place).expect("it is on the map");
    assert!(point.distance(pos2(0.4, 0.6)) < 0.01, "{point:?}");
}

#[test]
fn the_ground_in_view_is_that_of_the_picture_and_ends_in_the_distance()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    let corners = |pose: Pose| {
        let mut panel = panel_in_flight(pose);
        frame(&context, &mut panel, &map, Vec::new());
        let flown = Arc::clone(panel.flight.world().expect("it is there"));
        let (camera, _) = panel.flight.camera(pos2(0.5, 0.5), 400.0, 0.0).expect("a camera");
        return Sight { flown: &flown, camera, seen: camera.seen(1.0), canvas: SCREEN }.ground_in_view();
    };
    let above = corners(Pose::default());
    for (corner, wanted) in above.iter().zip([pos2(0.4, 0.6), pos2(0.6, 0.6), pos2(0.6, 0.4), pos2(0.4, 0.4)])
    {
        assert!(corner.distance(wanted) < 1e-3, "{above:?}");
    }
    let [near_left, near_right, far_right, far_left] = corners(Pose { heading: 0.0, tilt: 1.4 });
    assert!(far_right.distance(far_left) > 2.0 * near_right.distance(near_left), "it opens into the distance");
    assert!(far_left.y < near_left.y && far_left.is_finite() && far_left.distance(near_left) < 6.0, "over the horizon there is an end to it");
}

#[test]
fn the_small_map_leads_through_the_world()
{
    let context = egui::Context::default();
    context.all_styles_mut(|style| style.animation_time = 0.0);
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose { heading: 0.0, tilt: 0.6 });
    let large = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 800.0));
    let mut in_large = |panel: &mut MapPanelState, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(large), events, ..Default::default() };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                flight_canvas(ui, panel, &map);
            });
        });
    };
    in_large(&mut panel, Vec::new());
    let before = panel.camera.center;
    // Its middle is that of the land, and this is to the lower left of it.
    let at = pos2(50.0, 750.0);
    for event in [egui::Event::PointerMoved(at), press(at, egui::PointerButton::Primary, true), press(at, egui::PointerButton::Primary, false)]
    {
        in_large(&mut panel, vec![event]);
    }
    assert!(panel.camera.center.x < before.x && panel.camera.center.y > before.y, "{before:?} {:?}", panel.camera.center);
}

#[test]
fn a_shaded_world_has_the_shades_on_its_ground_and_no_marks_to_click()
{
    let context = egui::Context::default();
    context.all_styles_mut(|style| style.animation_time = 0.0);
    let map = map_with_a_world();
    let mut panel = panel_in_flight(Pose::default());
    frame(&context, &mut panel, &map, Vec::new());
    let marker = from_above(&panel, SECOND_MARKER);
    assert!(matches!(click(&context, &mut panel, &map, marker), Some(MapAction::Select(1))));
    panel.turn_shares();
    for _ in 0..40
    {
        frame(&context, &mut panel, &map, Vec::new());
    }
    assert!(!matches!(click(&context, &mut panel, &map, marker), Some(MapAction::Select(_))), "from afar the shades stand for the marks");
}

#[test]
fn what_lies_outside_of_the_picture_is_pointed_to_the_right_way()
{
    let context = egui::Context::default();
    let map = map_with_a_world();
    for (heading, east) in [(0.0, vec2(1.0, 0.0)), (std::f32::consts::FRAC_PI_2, vec2(0.0, -1.0))]
    {
        let mut panel = panel_in_flight(Pose { heading, tilt: 0.8 });
        frame(&context, &mut panel, &map, Vec::new());
        let flown = Arc::clone(panel.flight.world().expect("it is there"));
        let (camera, _) = panel.flight.camera(pos2(0.5, 0.5), 200.0, 0.0).expect("a camera");
        let sight = Sight { flown: &flown, camera, seen: camera.seen(1.0), canvas: SCREEN };
        let way = away(SCREEN.center(), sight.toward(pos2(0.9, 0.5))).normalized();
        assert!(away(way.to_pos2(), east.to_pos2()).length() < 1e-3, "{heading}: {way:?}");
        assert!(!SCREEN.contains(sight.toward(pos2(0.9, 0.5))));
    }
}

#[test]
fn a_group_opens_its_ring_here_too_and_closes_it_when_the_view_is_turned()
{
    let context = egui::Context::default();
    let mut map = map_with_a_world();
    let world = map.model.markers.get(1).expect("the sample has markers").world;
    map.model.markers.first_mut().expect("the sample has markers").world = world;
    let mut panel = panel_in_flight(Pose { heading: 0.5, tilt: 0.9 });
    frame(&context, &mut panel, &map, Vec::new());
    (panel.camera.center, panel.camera.zoom) = (SECOND_MARKER, 4.0);
    let rest = |panel: &mut MapPanelState| {
        for _ in 0..60
        {
            frame(&context, panel, &map, Vec::new());
        }
    };
    rest(&mut panel);
    // The mark stands on its stem above the place in the middle.
    let mark = pos2(SCREEN.center().x, SCREEN.center().y - STEM * 0.9_f32.sin());
    let above = pos2(mark.x, mark.y - 40.0);
    assert!(!matches!(click(&context, &mut panel, &map, above), Some(MapAction::SelectAlone(_))), "no ring is open yet");
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(mark)]);
    rest(&mut panel);
    assert!(matches!(click(&context, &mut panel, &map, above), Some(MapAction::SelectAlone(0))));
    assert!(matches!(click(&context, &mut panel, &map, mark), Some(MapAction::Select(_))), "the mark still opens all of them");
    panel.flight.lean(0.8, 0.0);
    frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(pos2(390.0, 200.0))]);
    rest(&mut panel);
    assert!(!matches!(click(&context, &mut panel, &map, above), Some(MapAction::SelectAlone(_))), "it is closed");
}
