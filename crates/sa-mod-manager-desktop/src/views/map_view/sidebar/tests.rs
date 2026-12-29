use super::*;
use eframe::egui::{Rect, pos2};
use super::super::super::super::window::sample_map;
use super::super::category_list::tests::counted_map;
use crate::capabilities::world_map::model::PlayerPlace;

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
                && text.galley.text().ends_with(" markers")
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
        assert!(drawn.list_title_bottom > 0.0 && list > LINE_HEIGHT, "open {is_open}: {list}");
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
        assert!(open > closed + 2.0 * LINE_HEIGHT, "{room:?}: {closed} closed, {open} open");
    }
}

/// Click where these words stand, and give what the route button answers and the
/// words that were drawn last.
fn click_words(context: &egui::Context, map: &ShownMap, words: &str) -> (Option<MapAction>, Vec<String>)
{
    let mut answer = None;
    // Large enough for the hint of the button to stand beside it.
    let mut run = |events: Vec<egui::Event>| -> Vec<(String, Rect)> {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 800.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| answer = route_button(ui, map).or(answer.take()));
        });
        let texts = output.shapes.iter().filter_map(|shape| {
            return if let egui::Shape::Text(text) = &shape.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None };
        });
        return texts.collect();
    };
    let at = run(Vec::new()).into_iter().find(|(text, _)| return text == words).expect("the words are drawn").1.center();
    let press = |pressed: bool| {
        return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
    };
    run(vec![egui::Event::PointerMoved(at)]);
    run(vec![press(true)]);
    run(vec![press(false)]);
    // A menu that has just opened finds its size first, and then fades in.
    let drawn = (0..20).map(|_| return run(Vec::new())).last().unwrap_or_default();
    return (answer, drawn.into_iter().map(|(text, _)| return text).collect());
}

#[test]
fn a_game_whose_saves_know_no_place_has_the_route_button_too()
{
    let mut map = sample_map();
    map.model.players.clear();
    let (answer, _) = click_words(&egui::Context::default(), &map, "Plan a route");
    assert!(matches!(answer, Some(MapAction::PlanRoute(None))), "the map asks where to start");
}

#[test]
fn with_more_than_one_person_the_route_button_asks_who_sets_out()
{
    let mut map = sample_map();
    let person = |name: &str, x: f64| {
        return PlayerPlace { name: Some(name.to_string()), world: [x, 0.0], area: None, is_start: false, is_home: false, is_played: false, is_live: false };
    };
    map.model.players = vec![person("Ann", 1.0), person("Ben", 2.0)];
    let context = egui::Context::default();
    let (answer, drawn) = click_words(&context, &map, "Plan a route");
    assert!(answer.is_none(), "the button only opens the menu");
    assert!(["From Ann", "From Ben"].iter().all(|choice| return drawn.iter().any(|text| return text == choice)), "{drawn:?}");
    let (answer, drawn) = click_words(&context, &map, "From Ben");
    assert!(matches!(answer, Some(MapAction::PlanRoute(Some([x, _]))) if x > 1.5), "the route starts with Ben");
    assert!(!drawn.iter().any(|text| return text == "From Ann"), "the menu closes with the choice: {drawn:?}");
}

/// The words of the sidebar as wide as it usually is, and where they stand.
fn words_beside(map: &ShownMap) -> Vec<(String, Rect)>
{
    return words_of(&mut MapPanelState::default(), map, 800.0);
}

/// The same with what was asked of the map, in a window that leaves so much height.
fn words_of(panel: &mut MapPanelState, map: &ShownMap, height: f32) -> Vec<(String, Rect)>
{
    let context = egui::Context::default();
    let mut words = Vec::new();
    for _ in 0..3
    {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(342.0, height))), ..Default::default() };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| map_sidebar(ui, panel, map, Path::new("X:/no-such-game")));
        });
        words = output.shapes.iter().filter_map(|shape| {
            return if let egui::Shape::Text(text) = &shape.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None };
        }).collect();
    }
    return words;
}

#[test]
fn a_route_is_planned_beside_the_filters_and_nobody_takes_a_line_of_the_list()
{
    let mut map = sample_map();
    let person = |name: Option<&str>| {
        return PlayerPlace { name: name.map(str::to_string), world: [1.0, 0.0], area: None, is_start: false, is_home: false, is_played: false, is_live: false };
    };
    map.model.players = vec![person(None)];
    let words = words_beside(&map);
    let at = |words: &[(String, Rect)], wanted: &str| return words.iter().find(|(text, _)| return text == wanted).map(|(_, rect)| return rect.center().y);
    let (filter, route) = (at(&words, "Missing").expect("the filter"), at(&words, "Plan a route").expect("the route"));
    assert!((filter - route).abs() < 3.0, "on one line: {filter} and {route}");
    let list = at(&words, "Categories").expect("the list");
    map.model.players = vec![person(Some("Ann")), person(Some("Ben"))];
    let words = words_beside(&map);
    assert!(at(&words, "Ann").is_none() && at(&words, "Ben").is_none(), "the button on the map goes to them");
    assert_eq!(at(&words, "Categories"), Some(list), "the list begins where it did");
}

/// The lines above the stops and the notes at the foot do not fit into a low window together.
#[test]
fn in_a_low_window_the_notes_make_room_for_a_route()
{
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let has_notes = |panel: &mut MapPanelState, height: f32| {
        return words_of(panel, &map, height).iter().any(|(text, _)| return text.starts_with("About this map"));
    };
    assert!(has_notes(&mut panel, 340.0), "without a route there is room for them");
    panel.plan_route(&map, [0.0, 0.0]);
    assert!(panel.route.is_some());
    assert_eq!([340.0, 460.0].map(|height| return has_notes(&mut panel, height)), [false, true]);
}

/// The eye beside the lists hides every category and brings them back, and nothing in the
/// sidebar moves for it.
#[test]
fn one_button_hides_every_category_and_shows_them_again()
{
    let map = counted_map();
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let mut drawn = |panel: &mut MapPanelState, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(342.0, 800.0))), events, ..Default::default() };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| map_sidebar(ui, panel, &map, Path::new("X:/no-such-game")));
        });
        return output.shapes.iter().filter_map(|shape| {
            return if let egui::Shape::Text(text) = &shape.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None };
        }).collect::<Vec<_>>();
    };
    let line_of = |words: &[(String, Rect)], wanted: &str| return words.iter().find(|(text, _)| return text == wanted).map(|(_, rect)| return rect.center().y);
    let _ = drawn(&mut panel, Vec::new());
    let words = drawn(&mut panel, Vec::new());
    let line = line_of(&words, "Categories").expect("the lists");
    let next_up = line_of(&words, "Next up");
    let eye = pos2(342.0 - ICON_BUTTON_SIDE / 2.0, line);
    let all = ListedCategories::of(&panel, &map).fitting.len();
    for is_hidden in [true, false]
    {
        for pressed in [true, false]
        {
            let press = egui::Event::PointerButton { pos: eye, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
            let _ = drawn(&mut panel, vec![egui::Event::PointerMoved(eye), press]);
        }
        let words = drawn(&mut panel, Vec::new());
        assert_eq!(panel.hidden_categories.len(), if is_hidden { all } else { 0 });
        let told = if is_hidden { format!("0/{all}") } else { all.to_string() };
        assert!(words.iter().any(|(text, _)| return *text == told), "{told} in {words:?}");
        assert_eq!((line_of(&words, "Categories"), line_of(&words, "Next up")), (Some(line), next_up), "nothing moves");
    }
}
