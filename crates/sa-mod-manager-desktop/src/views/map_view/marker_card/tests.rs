use super::*;
use super::super::super::super::window::sample_map;
use crate::capabilities::world_map::PlayerPlace;

#[test]
fn the_link_names_the_game_and_keeps_the_dollar_sign_of_an_item()
{
    let map = sample_map();
    let mut marker = map.model.markers.first().expect("a marker").clone();
    marker.item_id = "stunt_jumps_$t000".to_string();
    assert_eq!(
        marker_command(Path::new("D:\\Games\\Saints Row 2"), &map, &marker),
        "sa-mod-manager map --install 'D:\\Games\\Saints Row 2' --marker 'demo:tags:stunt_jumps_$t000' --open"
    );
}

#[test]
fn the_link_names_a_save_the_user_picked()
{
    let mut map = sample_map();
    map.save.is_picked = true;
    let marker = map.model.markers.first().expect("a marker").clone();
    let command = marker_command(Path::new("X:/game"), &map, &marker);
    assert!(command.starts_with("sa-mod-manager map 'X:/saves/slot' --install 'X:/game' "), "{command}");
}

#[test]
fn an_apostrophe_in_a_folder_is_read_back_by_the_shell()
{
    assert_eq!(quoted("D:\\Kevin's games"), "\"D:\\Kevin's games\"");
    assert_eq!(quoted("D:\\Kevin's $ave"), "'D:\\Kevin''s $ave'");
}

#[test]
fn a_card_knows_whether_the_route_leads_to_its_item_now()
{
    let mut map = sample_map();
    map.model.players = vec![PlayerPlace { name: None, world: [1.0, 1.0], area: None, is_start: false, is_home: false, is_played: true, is_live: false }];
    for marker in &mut map.model.markers
    {
        marker.state = MarkerState::Missing;
    }
    let missing: Vec<&MapMarker> = map.model.markers.iter().filter(|marker| return can_be_gone_to(&map, marker)).collect();
    let [one, other, ..] = missing.as_slice() else
    {
        panic!("the sample has two markers to go to");
    };
    let mut panel = MapPanelState::default();
    assert_eq!(OnRoute::of(&panel, one), OnRoute::NoRoute);
    panel.go_there(&map, &MarkerKey::of(one));
    assert_eq!((OnRoute::of(&panel, one), OnRoute::of(&panel, other)), (OnRoute::Next, OnRoute::Elsewhere));
    panel.go_there(&map, &MarkerKey::of(other));
    assert_eq!((OnRoute::of(&panel, one), OnRoute::of(&panel, other)), (OnRoute::Elsewhere, OnRoute::Next));
    assert_eq!(panel.route.as_ref().map(|route| return route.stops().len()), Some(2), "the first one is still on the route");
    map.model.players.clear();
    assert!(!map.model.markers.iter().any(|marker| return can_be_gone_to(&map, marker)), "nobody knows from where");
}

/// Draw the note of the sample's first marker once, with these events.
fn note_frame(context: &egui::Context, note: &str, events: Vec<egui::Event>) -> Option<String>
{
    let map = sample_map();
    let marker = map.model.markers.first().expect("a marker");
    let mut written = None;
    let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
        egui::CentralPanel::default().show(context, |ui| {
            written = note_field(ui, marker, note, 1);
        });
    });
    return written;
}

#[test]
fn a_note_that_is_emptied_keeps_its_field_and_the_keyboard()
{
    let context = egui::Context::default();
    let marker = sample_map().model.markers.first().expect("a marker").clone();
    let field = egui::Id::new(("map_item_note", 1u32, &marker.category, &marker.item_id)).with("text");
    note_frame(&context, "x", Vec::new());
    context.memory_mut(|memory| memory.request_focus(field));
    let backspace = egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let emptied = note_frame(&context, "x", vec![backspace]);
    assert_eq!(emptied.as_deref(), Some(""));
    // The empty note is gone from the file, and the user goes on typing.
    let written = note_frame(&context, "", vec![egui::Event::Text("new".to_string())]);
    assert_eq!(written.as_deref(), Some("new"));
    assert_eq!(context.memory(|memory| return memory.focused()), Some(field));
}

#[test]
fn all_that_can_be_done_with_an_item_fits_in_one_line_of_the_card()
{
    let mut map = sample_map();
    map.model.players = vec![PlayerPlace { name: None, world: [1.0, 1.0], area: None, is_start: false, is_home: false, is_played: true, is_live: false }];
    let mut marker = map.model.markers.first().expect("a marker").clone();
    marker.state = MarkerState::Missing;
    assert!(can_be_gone_to(&map, &marker) && marker.world.is_some());
    let place = Place::alone(&map, &marker);
    let card = CardFacts {
        game_root: Path::new("X:/game"),
        wanted: None,
        refused: None,
        by_hand: None,
        note: "",
        edition: 1,
        hiding: None,
        is_alone: true,
        on_route: OnRoute::NoRoute,
        near: &[],
        how_high: None,
    };
    let context = egui::Context::default();
    // The first frame does not know yet how large the letters are.
    for _ in 0..2
    {
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let shown = ui.scope(|ui| {
                    ui.set_width(CARD_WIDTH);
                    tools(ui, &map, &marker, &place, &card);
                });
                let size = shown.response.rect.size();
                assert!(size.x <= CARD_WIDTH + 0.5 && size.y < 48.0, "{size:?}");
            });
        });
    }
}

#[test]
fn the_height_of_a_thing_says_whether_to_look_up_or_down()
{
    let words = |how_high: HowHigh| return how_high_in_words(how_high, true);
    assert_eq!(words(HowHigh::UnderWater(7.2)), "Under water, 7 m deep");
    assert_eq!(words(HowHigh::Below), "Below the surface");
    assert_eq!(words(HowHigh::Up(39.4)), "Up high, 39 m above the ground around it");
    assert_eq!(words(HowHigh::Covered(None)), "Under a roof or a bridge");
    assert_eq!(words(HowHigh::Covered(Some(14.0))), "Under a roof or a bridge, 14 m above the ground around it");
    assert_eq!(how_high_in_words(HowHigh::Up(39.4), false), "Up high", "nobody says what this game counts in");
}
