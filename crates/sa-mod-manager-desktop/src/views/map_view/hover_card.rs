//! What is said about the marker, the place or the bubble under the pointer.

use eframe::egui;
use super::markers::{Bubble, look_of, shares_of};
use super::place::Place;
use super::super::chips::badge;
use super::super::state_marks::{Standing};
use super::super::super::theme::{self, colors};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::{MapMarker, MarkerState};

/// How many missing items a place names.
const NAMED_MISSING: usize = 8;

/// How many categories a bubble names.
const NAMED_CATEGORIES: usize = 7;

const TILE_SIDE: f32 = 22.0;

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
        ui.label(theme::muted(ui, match &marker.area
        {
            Some(area) => format!("{category} \u{b7} {area}"),
            None => category.to_string(),
        }));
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
        ui.label(standing.in_words());
    }
    if let Some(note) = note
    {
        ui.separator();
        ui.label(note);
    }
}

/// What the places under a bubble hold.
pub(super) fn bubble_hint(ui: &mut egui::Ui, map: &ShownMap, bubble: &Bubble)
{
    let shares = shares_of(map, bubble);
    let open: usize = shares.iter().map(|share| return share.open).sum();
    let title = if open == 0 { "Everything here is done".to_string() } else { format!("{open} left in {} places", bubble.spots.len()) };
    ui.label(theme::strong(ui, title, theme::SUBTITLE_SIZE));
    egui::Grid::new("map_bubble_hint").num_columns(3).spacing([10.0, 5.0]).show(ui, |ui| {
        for share in shares.iter().take(NAMED_CATEGORIES)
        {
            look_of(map, &share.id).tile(ui, TILE_SIDE);
            ui.label(map.category_name(&share.id));
            let done = share.all.saturating_sub(share.open);
            ui.label(egui::RichText::new(format!("{done} / {}", share.all)).color(colors(ui).muted));
            ui.end_row();
        }
    });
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
    let own = item.strip_prefix(place).unwrap_or(item).trim_start_matches([',', ':', ' ']);
    return if own.is_empty() { item } else { own };
}
