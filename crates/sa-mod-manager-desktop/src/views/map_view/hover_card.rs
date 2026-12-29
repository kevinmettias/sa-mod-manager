//! What is said about the marker, the place or the bubble under the pointer.

use eframe::egui::{self, Rect, pos2, vec2};
use super::category_list::{Beside, tally_line, tells_when};
use super::markers::{Bubble, look_of, look_of_marker, shares_of};
use super::place::Place;
use super::super::chips::badge;
use super::marker_card::{standing_badge, standing_ink};
use super::closed_areas::closed_strip;
use super::super::fact_table::{HINT_WIDTH, fact_table};
use super::super::hint::{Explained, are_names_only};
use super::super::super::theme::{self, colors};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::{ClosedArea, MapMarker, MarkerState};

/// How many missing items a place names.
const NAMED_MISSING: usize = 8;

/// How many categories a bubble names.
const NAMED_CATEGORIES: usize = 7;

const TILE_SIDE: f32 = 22.0;

/// The card of a bubble, and one category in it.
const BUBBLE_WIDTH: f32 = 290.0;
const SHARE_HEIGHT: f32 = 38.0;

/// How far a card on the map is from its mark, and from the edge of the window.
const FROM_MARK: f32 = 8.0;
const FROM_EDGE: f32 = 10.0;

/// How far below the top of its card a mark is.
const BELOW_TOP: f32 = 22.0;

/// What egui leaves between a card and what it belongs to.
const LEFT_BY_EGUI: f32 = 4.0;

/// What a click on a mark does, wherever a mark is.
pub(super) const OPENS_CARD: &str = "Click to open its card on the map";

/// Say more of a mark on the map. The card stands still beside the mark while the
/// pointer moves on it, whole in the window. `which` tells the marks apart: each
/// has a card of its own, which comes in at its place.
pub(super) fn hint_at_mark(map: &egui::Response, which: egui::Id, mark: Rect, add_contents: impl FnMut(&mut egui::Ui))
{
    let mut beside = map.clone();
    beside.id = map.id.with(which);
    let size = egui::AreaState::load(&map.ctx, egui::popup::tooltip_id(beside.id, 0)).and_then(|card| return card.size);
    let window = map.ctx.screen_rect().shrink(FROM_EDGE);
    let corner = card_corner(mark, size.unwrap_or(vec2(HINT_WIDTH, 0.0)), window);
    beside.rect = Rect::from_min_size(pos2(corner.x, corner.y - LEFT_BY_EGUI), egui::Vec2::ZERO);
    beside.explained_by(add_contents);
}

/// What a click on the thing does, for a reader who still wants to be told.
pub(super) fn click_line(ui: &mut egui::Ui, words: &str)
{
    if !are_names_only(ui.ctx())
    {
        ui.label(theme::muted(ui, words));
    }
}

/// Where a card of `size` goes: to the right of the mark, or to its left where
/// only that side has room.
fn card_corner(mark: Rect, size: egui::Vec2, window: Rect) -> egui::Pos2
{
    let right = mark.right() + FROM_MARK;
    let left = mark.left() - FROM_MARK - size.x;
    let along = if right + size.x > window.right() && left >= window.left() { left } else { right.min(window.right() - size.x) };
    let down = (mark.center().y - BELOW_TOP).min(window.bottom() - size.y);
    return pos2(along.max(window.left()), down.max(window.top()));
}

/// One item with its state, or a place with what is missing there.
pub(super) fn marker_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, note: Option<&str>)
{
    place_hint(ui, map, marker, (&Place::of(map, marker), true), note);
    click_line(ui, OPENS_CARD);
}

/// The same without what a click does, for where a click does something else.
pub(super) fn marker_facts(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker)
{
    place_hint(ui, map, marker, (&Place::of(map, marker), true), None);
}

/// The same for a place whose items are all named beside it already.
pub(super) fn named_place_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, note: Option<&str>)
{
    place_hint(ui, map, marker, (&Place::of(map, marker), false), note);
    click_line(ui, OPENS_CARD);
}

/// One item with its state, however many are at its place.
pub(super) fn item_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, note: Option<&str>)
{
    place_hint(ui, map, marker, (&Place::alone(map, marker), false), note);
    click_line(ui, OPENS_CARD);
}

/// The same without what a click does, for who has more to say of the item first.
pub(super) fn item_facts(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker)
{
    place_hint(ui, map, marker, (&Place::alone(map, marker), false), None);
}

fn place_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, (place, is_listed): (&Place<'_>, bool), note: Option<&str>)
{
    let name = if place.is_shared() { place.name(marker) } else { marker.item_name.as_str() };
    ui.horizontal(|ui| {
        look_of_marker(map, marker).tile(ui, TILE_SIDE);
        ui.label(theme::strong(ui, name, theme::SUBTITLE_SIZE));
    });
    ui.horizontal(|ui| {
        if place.is_shared()
        {
            let ink = standing_ink(ui, marker);
            badge(ui, &place.summary(), ink);
        }
        else
        {
            standing_badge(ui, marker);
        }
        let category = map.category_name(&marker.category);
        let given = marker.person.as_deref().filter(|person| return *person != name);
        let players = marker.characters.join(", ");
        let players = Some(players.as_str()).filter(|players| return !players.is_empty() && Some(*players) != given);
        let district = marker.district_in_words();
        let words = [given, players, Some(category), district.as_deref()];
        ui.label(theme::muted(ui, words.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")));
    });
    if place.is_shared() && is_listed
    {
        let missing = place.items.iter().filter(|(_, item)| return item.state == MarkerState::Missing);
        let (named, unnamed) = named_and_more(place.count(MarkerState::Missing), NAMED_MISSING);
        for (_, item) in missing.take(named)
        {
            ui.label(own_part(&item.item_name, name));
        }
        if unnamed > 0
        {
            ui.label(theme::muted(ui, format!("and {unnamed} more")));
        }
    }
    else if let Some(standing) = marker.standing.as_ref().filter(|standing| return !place.is_shared() && standing.says_more())
    {
        ui.set_width(HINT_WIDTH);
        ui.separator();
        fact_table(ui, standing, |_| return false);
    }
    if let Some(area) = closed_unsaid(map, marker)
    {
        ui.set_width(HINT_WIDTH);
        closed_strip(ui, area);
    }
    if let Some(note) = note
    {
        ui.separator();
        ui.label(note);
    }
}

/// The closed area a marker is in, unless what the package says about the item
/// warns of it already, or nothing is left to do there.
pub(super) fn closed_unsaid<'m>(map: &'m ShownMap, marker: &MapMarker) -> Option<&'m ClosedArea>
{
    let is_said = marker.standing.as_ref().is_some_and(|standing| return standing.facts.risk.is_some());
    if is_said || marker.state == MarkerState::Done
    {
        return None;
    }
    return map.model.closed_at(marker.world?).map(AsRef::as_ref);
}

/// The districts that these markers are in, the one with the most of them first:
/// `Jefferson, Glen Park and 2 more`.
fn districts_of(markers: &[&MapMarker]) -> Option<String>
{
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for area in markers.iter().filter_map(|marker| return marker.area.as_deref())
    {
        match counts.iter_mut().find(|(name, _)| return *name == area)
        {
            Some((_, count)) => *count = count.saturating_add(1),
            None => counts.push((area, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| return std::cmp::Reverse(*count));
    let names: Vec<&str> = counts.iter().map(|(name, _)| return *name).collect();
    return Some(match names.as_slice()
    {
        [] => return None,
        [only] => (*only).to_string(),
        [one, other] => format!("{one} and {other}"),
        [one, other, rest @ ..] => format!("{one}, {other} and {} more", rest.len()),
    });
}

/// What the places under a bubble hold, and how much of it can be done now.
pub(super) fn bubble_hint(ui: &mut egui::Ui, map: &ShownMap, bubble: &Bubble)
{
    let shares = shares_of(map, bubble);
    let markers: Vec<&MapMarker> = bubble.items().filter_map(|index| return map.model.markers.get(index)).collect();
    let open: usize = shares.iter().map(|share| return share.tally.left()).sum();
    let tells_when = tells_when(map);
    let now_of = |category: Option<&str>| {
        let of_it = markers.iter().filter(|marker| return category.is_none_or(|category| return marker.category == category));
        return Some(of_it.filter(|marker| return marker.can_be_done_now()).count()).filter(|_| return tells_when);
    };
    ui.set_width(BUBBLE_WIDTH);
    ui.horizontal(|ui| {
        let title = if open == 0 { "Everything here is done".to_string() } else { format!("{open} left here") };
        ui.label(theme::strong(ui, title, theme::SUBTITLE_SIZE));
        let now = now_of(None).filter(|_| return open > 0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match now
        {
            None => {}
            Some(0) => _ = ui.label(theme::muted(ui, "none now")),
            Some(count) =>
            {
                let ink = theme::ink(ui, colors(ui).accent);
                ui.label(theme::strong(ui, format!("{count} now"), theme::BODY_SIZE).color(ink));
            }
        });
    });
    if let Some(districts) = districts_of(&markers)
    {
        ui.label(theme::muted(ui, districts));
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let (named, unnamed) = named_and_more(shares.len(), NAMED_CATEGORIES);
    for share in shares.iter().take(named)
    {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SHARE_HEIGHT), egui::Sense::hover());
        let tile = Rect::from_center_size(pos2(row.left() + TILE_SIDE / 2.0, row.center().y), vec2(TILE_SIDE, TILE_SIDE));
        look_of(map, &share.id).paint_tile(ui.painter(), tile);
        let room = Rect::from_x_y_ranges(tile.right() + 10.0..=row.right(), row.y_range());
        let now = now_of(Some(&share.id)).filter(|count| return *count > 0 && *count < open).map_or(Beside::Nothing, |count| return Beside::Count(count, "now"));
        tally_line(ui, ui.painter(), room, map.category_name(&share.id), &share.tally, now, colors(ui).line);
    }
    ui.add_space(4.0);
    if unnamed > 0
    {
        ui.label(theme::muted(ui, format!("and {unnamed} more categories")));
    }
    click_line(ui, "Click to zoom in");
}

/// How many of `all` a card names when it names about `most`, and how many it only
/// counts. The line that counts takes the room of one: it never stands for one alone.
pub(super) fn named_and_more(all: usize, most: usize) -> (usize, usize)
{
    let named = if all <= most.saturating_add(1) { all } else { most };
    return (named, all.saturating_sub(named));
}

/// What an item's name says beyond the name of its place.
pub(super) fn own_part<'a>(item: &'a str, place: &str) -> &'a str
{
    let is_break = |letter: char| return [',', ':', ' '].contains(&letter);
    let rest = item.strip_prefix(place).filter(|rest| return rest.starts_with(is_break));
    let own = rest.unwrap_or(item).trim_start_matches(is_break);
    return if own.is_empty() { item } else { own };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn a_card_on_the_map_stands_beside_its_mark_and_whole_in_the_window()
    {
        let window = Rect::from_min_max(pos2(10.0, 10.0), pos2(990.0, 690.0));
        let size = vec2(300.0, 200.0);
        let card_of = |x: f32, y: f32| {
            let mark = Rect::from_center_size(pos2(x, y), vec2(20.0, 20.0));
            let card = Rect::from_min_size(card_corner(mark, size, window), size);
            assert!(window.expand(0.01).contains_rect(card), "{card:?} is cut off");
            assert!(!card.intersects(mark), "{card:?} covers its mark {mark:?}");
            return (card, mark);
        };
        let (card, mark) = card_of(400.0, 300.0);
        assert!(card.left() > mark.right() && card.y_range().contains(mark.center().y));
        let (card, mark) = card_of(900.0, 680.0);
        assert!(card.right() < mark.left(), "it changes sides where the window ends");
        card_of(30.0, 12.0);

        // Wider than either side has room: it is whole, and covers what it must.
        let narrow = Rect::from_min_max(pos2(10.0, 10.0), pos2(390.0, 690.0));
        let mark = Rect::from_center_size(pos2(200.0, 300.0), vec2(20.0, 20.0));
        assert!(narrow.expand(0.01).contains_rect(Rect::from_min_size(card_corner(mark, size, narrow), size)));
    }

    #[test]
    fn a_card_never_counts_a_single_one_that_it_could_name()
    {
        assert_eq!(named_and_more(3, 7), (3, 0));
        assert_eq!(named_and_more(8, 7), (8, 0));
        assert_eq!(named_and_more(9, 7), (7, 2));
    }

    #[test]
    fn a_bubble_names_the_districts_with_the_most_in_it()
    {
        let map = sample_map();
        let marker = map.model.markers.first().expect("the sample has markers");
        let told = |areas: &[&str]| {
            let markers: Vec<MapMarker> =
                areas.iter().map(|area| return MapMarker { area: Some((*area).to_string()), ..marker.clone() }).collect();
            return districts_of(&markers.iter().collect::<Vec<_>>());
        };
        assert_eq!(told(&[]), None);
        assert_eq!(told(&["Ganton"]).as_deref(), Some("Ganton"));
        assert_eq!(told(&["Ganton", "Idlewood", "Idlewood"]).as_deref(), Some("Idlewood and Ganton"));
        assert_eq!(told(&["Ganton", "Idlewood", "Idlewood", "Jefferson", "Market"]).as_deref(), Some("Idlewood, Ganton and 2 more"));
    }
}
