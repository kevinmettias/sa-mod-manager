//! The page as a phone gets it, over a real line of this PC to itself.

use super::content::{Kind, Mark, Now, Picture, PictureFormat, Places, Player, State, Way};
use super::PhoneMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Only this PC can call it, so Windows asks nobody whether it may.
fn opened() -> PhoneMap
{
    return PhoneMap::open(Ipv4Addr::LOCALHOST).expect("a port of this PC");
}

fn place_and_front(map: &PhoneMap) -> (SocketAddr, String)
{
    let address = map.address();
    let (place, key) = address.strip_prefix("http://").expect("an address").split_once('/').expect("a key");
    return (place.parse().expect("a place"), format!("/{key}"));
}

fn call(place: SocketAddr) -> TcpStream
{
    let line = TcpStream::connect_timeout(&place, Duration::from_secs(5)).expect("somebody answers");
    line.set_read_timeout(Some(Duration::from_secs(5))).expect("a time limit");
    return line;
}

/// One answer: its head, and what it brings.
fn answer(line: &mut TcpStream) -> (String, Vec<u8>)
{
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") && line.read(&mut byte).unwrap_or(0) == 1
    {
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).expect("a head is text");
    let length = head.lines().find_map(|line| return line.strip_prefix("Content-Length: ")).map_or(0, |length| return length.parse().expect("a length"));
    let mut body = vec![0_u8; length];
    line.read_exact(&mut body).expect("the whole answer");
    return (head, body);
}

fn asked(line: &mut TcpStream, method: &str, path: &str) -> (String, Vec<u8>)
{
    write!(line, "{method} {path} HTTP/1.1\r\nHost: map\r\n\r\n").expect("a request");
    return answer(line);
}

fn json(body: &[u8]) -> serde_json::Value
{
    return serde_json::from_slice(body).expect("JSON");
}

#[test]
fn a_phone_with_the_address_sees_the_map_and_what_is_new()
{
    let map = opened();
    map.show_picture(Picture { bytes: vec![1, 2, 3], format: PictureFormat::Jpeg });
    map.show_icons(vec![Picture { bytes: vec![4, 5], format: PictureFormat::Png }]);
    let mark = Mark { name: "A tag".to_string(), at: [0.25, 0.5], state: State::Later, is_unsaved: true, ..Mark::default() };
    let kind = Kind { name: "Tags".to_string(), icon: Some(0), ..Kind::default() };
    let places = Places { title: "A game".to_string(), kinds: vec![kind], marks: vec![mark], is_in_metres: true };
    map.show_places(&places).expect("numbers");
    map.show_way(None).expect("nothing");
    let player = Player { at: [0.5, 0.5], turned: Some(90.0), is_live: true, ..Player::default() };
    map.show_now(Now { player: Some(player), unsaved: 1 });
    assert_eq!(map.asked_ago(), None);

    let (place, front) = place_and_front(&map);
    let mut line = call(place);
    let (head, page) = asked(&mut line, "GET", &front);
    assert!(head.starts_with("HTTP/1.1 200 OK") && head.contains("text/html") && head.contains("default-src 'none'"), "{head}");
    assert!(String::from_utf8_lossy(&page).contains("map.js"));
    // The same line is good for all of them.
    let (head, picture) = asked(&mut line, "GET", &format!("{front}picture?1"));
    assert_eq!((head.contains("image/jpeg"), head.contains("immutable"), picture), (true, true, vec![1, 2, 3]));
    assert_eq!(asked(&mut line, "GET", &format!("{front}icon/0")).1, [4, 5]);
    let (head, body) = asked(&mut line, "GET", &format!("{front}places.json"));
    assert!(head.contains("no-store"), "{head}");
    assert_eq!(json(&body)["marks"][0]["state"], "later");
    assert_eq!(json(&asked(&mut line, "GET", &format!("{front}way.json")).1), serde_json::Value::Null);
    let now = json(&asked(&mut line, "GET", &format!("{front}now.json")).1);
    assert_eq!((&now["places"], &now["unsaved"], &now["player"]["turned"]), (&1.into(), &1.into(), &90.0.into()));

    // The same again is nothing new, something else is.
    map.show_places(&places).expect("numbers");
    map.show_places(&Places { title: "Another".to_string(), ..places }).expect("numbers");
    assert_eq!(json(&asked(&mut line, "GET", &format!("{front}now.json")).1)["places"], 2);
    assert!(map.asked_ago().is_some_and(|ago| return ago < Duration::from_secs(5)));
}

#[test]
fn without_the_key_nothing_is_said()
{
    let map = opened();
    map.show_picture(Picture { bytes: vec![1], format: PictureFormat::Png });
    let (place, front) = place_and_front(&map);
    for path in ["/", "/map.js", "/now.json", "/abcdefghjkmn/", front.trim_end_matches('/')]
    {
        let (head, body) = asked(&mut call(place), "GET", path);
        assert!(head.starts_with("HTTP/1.1 404") && body.is_empty(), "{path}: {head}");
        assert!(!head.contains("map") && !head.to_lowercase().contains("server"), "{head}");
    }
    assert_eq!(map.asked_ago(), None);
    for path in [format!("{front}../now.json"), format!("{front}icon/9"), format!("{front}icon/-1"), format!("{front}places.json")]
    {
        assert!(asked(&mut call(place), "GET", &path).0.starts_with("HTTP/1.1 404"), "{path}");
    }
}

#[test]
fn nothing_can_be_changed_over_it()
{
    let map = opened();
    let (place, front) = place_and_front(&map);
    for method in ["POST", "PUT", "DELETE", "OPTIONS", "HEAD"]
    {
        let (head, body) = asked(&mut call(place), method, &front);
        assert!(head.starts_with("HTTP/1.1 405") && body.is_empty(), "{method}: {head}");
    }
    let mut line = call(place);
    line.write_all(b"POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc").expect("sent");
    let mut rest = Vec::new();
    assert_eq!((line.read_to_end(&mut rest).unwrap_or(0), rest.len()), (0, 0), "the line is simply closed");
}

#[test]
fn whoever_asks_all_the_time_has_to_wait()
{
    let map = opened();
    let (place, front) = place_and_front(&map);
    let mut line = call(place);
    let begun = Instant::now();
    let refused = (0..400).filter(|_| return asked(&mut line, "GET", &format!("{front}now.json")).0.starts_with("HTTP/1.1 429")).count();
    assert!(refused > 0 || begun.elapsed() > Duration::from_secs(3), "{refused} in {:?}", begun.elapsed());
}

#[test]
fn nobody_can_take_all_lines_away_for_good()
{
    let map = opened();
    let (place, front) = place_and_front(&map);
    let held: Vec<TcpStream> = (0..60).map(|_| return call(place)).collect();
    drop(held);
    let until = Instant::now() + Duration::from_secs(10);
    let is_answered = || {
        let mut line = call(place);
        let sent = write!(line, "GET {front} HTTP/1.1\r\n\r\n");
        let mut first = [0_u8; 12];
        return sent.is_ok() && line.read_exact(&mut first).is_ok() && &first == b"HTTP/1.1 200";
    };
    while !is_answered()
    {
        assert!(Instant::now() < until, "the page is still not answered");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn switched_off_it_answers_nobody()
{
    let map = opened();
    let (place, front) = place_and_front(&map);
    let mut line = call(place);
    assert!(asked(&mut line, "GET", &front).0.starts_with("HTTP/1.1 200"));
    let first = map.address();
    drop(map);
    // The phone that was looking hears nothing more on its line either.
    drop(write!(line, "GET {front} HTTP/1.1\r\n\r\n"));
    let mut rest = Vec::new();
    drop(line.read_to_end(&mut rest));
    assert!(rest.is_empty());
    let until = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect_timeout(&place, Duration::from_millis(200)).is_ok()
    {
        assert!(Instant::now() < until, "the port is still open");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_ne!(opened().address(), first, "each time it has another key");
}

#[test]
fn a_way_is_sent_as_it_is_drawn()
{
    let map = opened();
    let way = Way { name: "CD 7".to_string(), line: vec![[0.1, 0.2], [0.3, 0.4]], distance: Some("340 m".to_string()), stops: 12, ..Way::default() };
    map.show_way(Some(&way)).expect("numbers");
    let (place, front) = place_and_front(&map);
    let told = json(&asked(&mut call(place), "GET", &format!("{front}way.json")).1);
    assert_eq!((&told["name"], &told["stops"], told["line"].as_array().map(Vec::len)), (&"CD 7".into(), &12.into(), Some(2)));
}

#[test]
fn a_phone_can_put_the_map_on_its_home_screen()
{
    let map = opened();
    let (place, front) = place_and_front(&map);
    let mut line = call(place);
    let (head, page) = asked(&mut line, "GET", &front);
    let html = String::from_utf8_lossy(&page).to_string();
    assert!(head.contains("text/html") && html.contains("rel=\"manifest\"") && html.contains("apple-touch-icon") && html.contains("apple-mobile-web-app-capable") && html.contains("theme-color"), "{html}");
    let (head, manifest) = asked(&mut line, "GET", &format!("{front}manifest.webmanifest"));
    assert!(head.contains("application/manifest+json"), "{head}");
    let told = json(&manifest);
    assert_eq!((&told["display"], &told["start_url"]), (&"standalone".into(), &"./".into()));
    for icon in ["icon-192.png", "icon-512.png", "icon-maskable-512.png", "apple-touch-icon.png"]
    {
        let (head, body) = asked(&mut line, "GET", &format!("{front}{icon}"));
        assert!(head.contains("image/png") && body.starts_with(&[0x89, b'P', b'N', b'G']), "{icon}: {head}");
    }
}
