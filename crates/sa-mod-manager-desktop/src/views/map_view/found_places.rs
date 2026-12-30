//! The few places that a search or a filter leaves on the map. One dark mark on a
//! colourful map is easily overlooked, so each of them has a ring round it and its name
//! beside it, however far away the map is. When a search finds nothing that is in sight,
//! the map goes there.

use eframe::egui::{self, Color32, Context, Id, Rect, Stroke};
use std::time::Duration;
use super::category_spotlight::Spotlight;
use super::mark_motion::beat;
use super::markers::{Marks, Spot, at_opacity};
use super::super::super::window::{MapPanelState, ShownMap, VenueKind};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::MapMarker;

/// More places than these are not few.
const MOST_PLACES: usize = 12;

/// What several names have in common is a name from so many letters on.
const SHORTEST_SHARED: usize = 5;

/// The ring round a place: how far from its mark, and how thick.
pub(super) const RING: f32 = 4.5;
const RING_LINE: f32 = 2.0;

/// How far the wave goes that shows where the places are.
const WAVE: f32 = 30.0;

/// How long nothing is typed before the map goes to what was found, in seconds.
const REST: f64 = 0.45;

/// Whether so many places are the few that were asked for. On a route the stops have
/// numbers, and a place that is moved has a ring of its own.
pub(super) fn are_few(panel: &MapPanelState, places: usize) -> bool
{
    let is_asked_for = panel.is_filtered() && panel.route.is_none() && !panel.calibrating;
    return is_asked_for && (1..=MOST_PLACES).contains(&places);
}

/// What such a place is called: the item, or what all of the items there have in common.
pub(super) fn name_of<'m>(map: &'m ShownMap, spot: &Spot, marker: &'m MapMarker) -> &'m str
{
    let others = spot.items.iter().filter_map(|index| return map.model.markers.get(*index));
    let shared = others.fold(marker.item_name.as_str(), |shared, other| return shared_words(shared, &other.item_name));
    if !shared.is_empty()
    {
        return shared;
    }
    return marker.person.as_deref().unwrap_or_else(|| return map.category_name(&marker.category));
}

/// The whole words that both names begin with, `Driving school` of `Driving school: The 360`
/// and `Driving school (Back to School)`. One short word says nothing about a place.
fn shared_words<'n>(name: &'n str, other: &str) -> &'n str
{
    if name == other
    {
        return name;
    }
    let same: usize = name.chars().zip(other.chars()).take_while(|(one, two)| return one == two).map(|(one, _)| return one.len_utf8()).sum();
    let ends_word = |rest: Option<&str>| return rest.is_none_or(|rest| return !rest.starts_with(char::is_alphanumeric));
    let is_whole = ends_word(name.get(same..)) && ends_word(other.get(same..));
    let begin = name.get(..same).unwrap_or_default();
    let words = if is_whole { begin } else { begin.rfind(|letter: char| return !letter.is_alphanumeric()).and_then(|end| return begin.get(..end)).unwrap_or_default() };
    // What follows a colon or is in brackets is about the one item.
    let words = words.split([':', '(']).next().unwrap_or_default().trim_end_matches(|letter: char| return !letter.is_alphanumeric());
    return if words.chars().count() < SHORTEST_SHARED { "" } else { words };
}

/// A ring round each of these spots, and a wave when they are others than before.
pub(super) fn draw_rings(painter: &egui::Painter, marks: &Marks, map: &ShownMap, spotlight: &Spotlight)
{
    let fronts: Vec<usize> = marks.spots.iter().map(|spot| return spot.front).collect();
    let wave = beat(painter.ctx(), Id::new("map_found_beat"), &fronts);
    for spot in &marks.spots
    {
        let Some(marker) = map.model.markers.get(spot.front).filter(|_| return !spot.is_faded) else
        {
            continue;
        };
        let (point, grown) = marks.drawn(spot);
        let ring = marks.radius() + RING;
        let painter = at_opacity(painter, grown * spotlight.opacity(spotlight.on(&marker.category)));
        if let Some(part) = wave
        {
            painter.circle_stroke(point, ring + part * WAVE, Stroke::new(3.0 * (1.0 - part), Color32::WHITE.gamma_multiply(0.85 * (1.0 - part))));
        }
        painter.circle_stroke(point, ring, Stroke::new(RING_LINE + 2.5, Color32::from_black_alpha(120)));
        painter.circle_stroke(point, ring, Stroke::new(RING_LINE, Color32::WHITE));
    }
}

/// What was searched for last, and since when.
#[derive(Clone)]
struct Typed
{
    search: String,
    since: f64,
    is_followed: bool,
}

/// Go to what a search found once the typing rests, unless some of it is in sight.
pub(super) fn follow_search(context: &Context, panel: &mut MapPanelState, map: &ShownMap, (canvas, placed): (Rect, Rect))
{
    let id = Id::new("map_search_followed");
    let now = context.input(|input| return input.time);
    let search = panel.search.trim();
    let last = context.data(|data| return data.get_temp::<Typed>(id));
    let keep = |is_followed: bool, since: f64| {
        let typed = Typed { search: search.to_string(), since, is_followed };
        context.data_mut(|data| data.insert_temp(id, typed));
    };
    let Some(last) = last.filter(|last| return last.search == search) else
    {
        keep(search.is_empty(), now);
        context.request_repaint_after(Duration::from_secs_f64(REST));
        return;
    };
    if last.is_followed
    {
        return;
    }
    let left = last.since + REST - now;
    if left > 0.0
    {
        context.request_repaint_after(Duration::from_secs_f64(left));
        return;
    }
    keep(true, last.since);
    let words = (!search.is_empty()).then(|| return SearchWords::new(search));
    let shown = map.model.markers.iter().filter(|marker| return panel.shows_with(map, marker, words.as_ref()));
    let sold = map.venues().filter(|chain| return panel.shows_venue_with(map, *chain, words.as_ref())).flat_map(VenueKind::worlds);
    let sold = sold.filter(|world| return panel.is_region_shown(map, *world)).filter_map(|world| return map.place_of(world));
    let places = shown.filter_map(|marker| return map.place(marker)).chain(sold);
    let places: Vec<egui::Pos2> = places.map(|at| return placed.lerp_inside(at.to_vec2())).collect();
    if !places.is_empty() && !places.iter().any(|place| return canvas.contains(*place))
    {
        panel.fit_wanted = true;
        context.request_repaint();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn only_what_was_asked_for_can_be_few()
    {
        let mut panel = MapPanelState::default();
        assert!(!are_few(&panel, 3), "a game with three places has nothing to be looked for");
        panel.search = "barn".to_string();
        assert!(are_few(&panel, 1) && are_few(&panel, MOST_PLACES));
        assert!(!are_few(&panel, 0) && !are_few(&panel, MOST_PLACES + 1));
        panel.calibrating = true;
        assert!(!are_few(&panel, 1));
    }

    #[test]
    fn names_share_whole_words()
    {
        assert_eq!(shared_words("Driving school: The 360", "Driving school (Back to School)"), "Driving school");
        assert_eq!(shared_words("Driving school", "Driving school: The 360"), "Driving school");
        assert_eq!(shared_words("Driving school: The 360", "Driving school: The 180"), "Driving school");
        assert_eq!(shared_words("Race 1", "Race 2"), "", "it does not say which race");
        assert_eq!(shared_words("Quarry 1", "Quarry 12"), "Quarry");
        assert_eq!(shared_words("Same", "Same"), "Same");
        assert_eq!(shared_words("Löwe", "Lamm"), "");
    }

    #[test]
    fn several_items_at_one_place_are_told_by_what_they_share()
    {
        let map = sample_map();
        let marker = map.model.markers.first().expect("the sample has markers").clone();
        let mut spot = Spot::sample(pos2(0.5, 0.5), 0, false);
        assert_eq!(name_of(&map, &spot, &marker), marker.item_name);
        spot.items = std::sync::Arc::new(vec![0, 1]);
        assert_eq!(name_of(&map, &spot, &marker), map.category_name(&marker.category));
        let given = MapMarker { person: Some("Giver".to_string()), ..marker };
        assert_eq!(name_of(&map, &spot, &given), "Giver");
    }

    /// Whether the map wants to go somewhere after the search has rested for so long.
    fn goes_there(canvas: Rect, seconds: f64) -> bool
    {
        let map = sample_map();
        let mut panel = MapPanelState::default();
        let context = Context::default();
        let placed = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 1000.0));
        let mut frame = |panel: &mut MapPanelState, time: f64| {
            let _ = context.run(egui::RawInput { time: Some(time), ..Default::default() }, |context| follow_search(context, panel, &map, (canvas, placed)));
        };
        frame(&mut panel, 1.0);
        panel.search = map.model.markers.iter().find(|marker| return map.place(marker).is_some()).expect("one has a place").item_name.clone();
        frame(&mut panel, 2.0);
        frame(&mut panel, 2.0 + seconds);
        return panel.fit_wanted;
    }

    #[test]
    fn the_map_goes_to_what_is_out_of_sight_once_the_typing_rests()
    {
        let elsewhere = Rect::from_min_size(pos2(5000.0, 5000.0), vec2(400.0, 300.0));
        assert!(!goes_there(elsewhere, REST / 2.0), "somebody still types");
        assert!(goes_there(elsewhere, REST * 1.5));
        assert!(!goes_there(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 1000.0)), REST * 1.5), "it is in sight");
    }
}
