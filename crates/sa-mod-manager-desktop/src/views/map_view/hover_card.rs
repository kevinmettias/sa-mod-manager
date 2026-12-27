//! What is said about the marker, the place or the bubble under the pointer.

use eframe::egui::{self, Rect, pos2, vec2};
use super::category_list::{tally_line, tells_when};
use super::markers::{Bubble, look_of, shares_of};
use super::place::Place;
use super::super::chips::badge;
use super::closed_areas::closed_strip;
use super::super::fact_table::{HINT_WIDTH, fact_table};
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::{ClosedArea, MapMarker, MarkerState};

/// How many missing items a place names.
const NAMED_MISSING: usize = 8;

/// How many categories a bubble names.
const NAMED_CATEGORIES: usize = 7;

/// How far beside its row a hint opens: past the scroll bar and the handle.
const BESIDE: f32 = 26.0;

const TILE_SIDE: f32 = 22.0;

/// The card of a bubble, and one category in it.
const BUBBLE_WIDTH: f32 = 290.0;
const SHARE_HEIGHT: f32 = 38.0;

/// Say more of a row in the list beside the map. This opens over the map: below
/// the row it would cover the ones that are looked at next.
pub(super) fn hint_beside(row: &egui::Response, add_contents: impl FnOnce(&mut egui::Ui))
{
    let mut beside = row.clone();
    beside.rect = egui::Rect::from_min_size(egui::pos2(row.rect.right() + BESIDE, row.rect.top()), egui::Vec2::ZERO);
    beside.on_hover_ui(add_contents);
}

/// One item with its state, or a place with what is missing there.
pub(super) fn marker_hint(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker, note: Option<&str>)
{
    let place = Place::of(map, marker);
    let name = if place.is_shared() { place.name(marker) } else { marker.item_name.as_str() };
    ui.horizontal(|ui| {
        look_of(map, &marker.category).tile(ui, TILE_SIDE);
        ui.label(theme::strong(ui, name, theme::SUBTITLE_SIZE));
    });
    ui.horizontal(|ui| {
        if place.is_shared()
        {
            badge(ui, &place.summary(), Standing::of(marker).color());
        }
        else
        {
            badge(ui, Standing::of(marker).word(), Standing::of(marker).color());
        }
        let category = map.category_name(&marker.category);
        let given = marker.person.as_deref().filter(|person| return *person != name);
        let words = [given, Some(category), marker.area.as_deref()];
        ui.label(theme::muted(ui, words.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")));
    });
    if place.is_shared()
    {
        let missing = place.items.iter().filter(|(_, item)| return item.state == MarkerState::Missing);
        for (_, item) in missing.take(NAMED_MISSING)
        {
            ui.label(own_part(&item.item_name, name));
        }
        let unnamed = place.count(MarkerState::Missing).saturating_sub(NAMED_MISSING);
        if unnamed > 0
        {
            ui.label(theme::muted(ui, format!("and {unnamed} more")));
        }
    }
    else if let Some(standing) = marker.standing.as_ref().filter(|standing| return standing.says_more())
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
    for share in shares.iter().take(NAMED_CATEGORIES)
    {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SHARE_HEIGHT), egui::Sense::hover());
        let tile = Rect::from_center_size(pos2(row.left() + TILE_SIDE / 2.0, row.center().y), vec2(TILE_SIDE, TILE_SIDE));
        look_of(map, &share.id).paint_tile(ui.painter(), tile);
        let room = Rect::from_x_y_ranges(tile.right() + 10.0..=row.right(), row.y_range());
        let now = now_of(Some(&share.id)).filter(|count| return *count > 0 && *count < open).map(|count| return (count, "now"));
        tally_line(ui, ui.painter(), room, map.category_name(&share.id), &share.tally, now, colors(ui).line);
    }
    ui.add_space(4.0);
    let unnamed = shares.len().saturating_sub(NAMED_CATEGORIES);
    if unnamed > 0
    {
        ui.label(theme::muted(ui, format!("and {unnamed} more categories")));
    }
    ui.label(theme::muted(ui, "Click to zoom in"));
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
