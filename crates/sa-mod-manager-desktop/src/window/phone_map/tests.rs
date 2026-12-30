#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
//! The map as it goes to a phone, over a line of this PC to itself.

use super::*;
use crate::window::sample_map;
use std::io::{Read, Write};
use std::net::TcpStream;

/// What the page answers to one question.
fn asked(state: &PhoneMapState, name: &str) -> Vec<u8>
{
    let (address, _) = state.address().expect("it is switched on");
    let (place, key) = address.strip_prefix("http://").expect("an address").split_once('/').expect("a key");
    let mut line = TcpStream::connect(place).expect("it answers");
    line.set_read_timeout(Some(Duration::from_secs(10))).expect("a time limit");
    write!(line, "GET /{key}{name} HTTP/1.0\r\n\r\n").expect("a question");
    let mut answer = Vec::new();
    line.read_to_end(&mut answer).expect("an answer");
    let end = answer.windows(4).position(|part| return part == b"\r\n\r\n").expect("a head");
    return answer.split_off(end + 4);
}

fn json(state: &PhoneMapState, name: &str) -> serde_json::Value
{
    return serde_json::from_slice(&asked(state, name)).expect("JSON");
}

#[test]
fn a_phone_sees_the_city_the_places_the_way_and_the_player()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    panel.show(Ok(sample_map()));
    panel.pose_player([10.0, 10.0], Some([0.0, 1.0]));
    panel.follow_player(&context, Some(std::path::Path::new("X:/game")));
    let map = panel.map.clone().expect("the map is shown");
    panel.plan_route(&map, [10.0, 10.0]);
    let mut state = PhoneMapState::default();
    assert!(!state.is_on() && state.address().is_none());
    state.open_for_this_pc();
    assert_eq!(state.has_been_seen(), (false, false));

    let until = Instant::now() + Duration::from_secs(60);
    loop
    {
        state.on.as_mut().expect("it is on").follow(&context, &panel, "A game");
        if state.on.as_ref().is_some_and(|on| return on.city_coming.is_none())
        {
            break;
        }
        assert!(Instant::now() < until, "the picture of the city is not made");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(asked(&state, "picture").starts_with(&[0xFF, 0xD8]), "a JPEG");
    let places = json(&state, "places.json");
    assert_eq!(places["title"], "A game");
    assert!(places["marks"].as_array().is_some_and(|marks| return !marks.is_empty()));
    let now = json(&state, "now.json");
    assert_eq!((&now["player"]["is_live"], &now["picture"]), (&true.into(), &1.into()));
    // North is up on this map.
    let turned = now["player"]["turned"].as_f64().expect("where they look");
    assert!(turned.min(360.0 - turned) < 0.5, "{turned}");
    let way = json(&state, "way.json");
    assert!(way["stops"].as_u64().is_some_and(|stops| return stops > 0), "{way}");
    assert_eq!(state.has_been_seen(), (true, true));

    state.turn(false);
    assert!(!state.is_on() && state.address().is_none());
}

#[test]
fn an_icon_becomes_a_picture_file()
{
    let mut image = egui::ColorImage::new([3, 2], egui::Color32::TRANSPARENT);
    image.pixels[0] = egui::Color32::from_rgba_unmultiplied(200, 100, 50, 128);
    let read = image::load_from_memory(&png_of(&image).expect("a file")).expect("a picture").to_rgba8();
    assert_eq!((read.dimensions(), read.get_pixel(1, 0).0), ((3, 2), [0, 0, 0, 0]));
    let [red, green, blue, alpha] = read.get_pixel(0, 0).0;
    assert!(alpha == 128 && red.abs_diff(200) < 3 && green.abs_diff(100) < 3 && blue.abs_diff(50) < 3);
}
