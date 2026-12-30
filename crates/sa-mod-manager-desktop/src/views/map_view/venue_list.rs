//! The list of the places that have no item of their own, such as the shops: how much is
//! left to get in each, and with a click where they are.

use eframe::egui::{self, Rect, Vec2, pos2, vec2};
use super::MapAction;
use super::card_beside::said_beside;
use super::category_list::{Beside, NOW, only_button, shortened_line, tally_line};
use super::route_line::length_in_words;
use super::venue_marks::{look_of_places, standing_of};
use super::super::cards::paint_fold_mark;
use super::super::hint::{Explained, Hint};
use super::super::hints::venues as hints;
use super::super::icons::{Icon, icon_toggle};
use super::pointed::light_row;
use super::super::progress_marks::share_of;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::page_parts::thousands;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, VenueKind, ShownMap};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::progress::ShoppingList;
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::tally::Tally;

const ROW_HEIGHT: f32 = 46.0;
const TILE_SIDE: f32 = 27.0;
const EYE_ROOM: f32 = 28.0;
const ONLY_ROOM: f32 = 46.0;

/// A list of more kinds than this begins with its headings, each with what is below it.
const FOLDED_FROM: usize = 16;
/// The first heading begins open when it has no more kinds than this: a longer one would push
/// all others out of sight.
const FEW_KINDS: usize = 8;
const HEADING_HEIGHT: f32 = 24.0;

/// So many of them stand above the markers that a search finds.
const MOST_FOUND: usize = 4;

/// Put what has the same name together, where the first of them stands. A package can name a
/// heading in several places, and the user's own map file adds kinds behind all others.
fn gather<Thing>(things: &mut [Thing], name: impl Fn(&Thing) -> Option<String>)
{
    let mut names: Vec<Option<String>> = Vec::new();
    for thing in things.iter()
    {
        let name = name(thing);
        if !names.contains(&name)
        {
            names.push(name);
        }
    }
    things.sort_by_cached_key(|thing| {
        let name = name(thing);
        return names.iter().position(|known| return *known == name);
    });
}

/// The shops that the filters let through, switched off or not, each beside the others of its
/// heading.
pub(super) fn listed_venues<'m>(panel: &MapPanelState, map: &'m ShownMap) -> Vec<VenueKind<'m>>
{
    let is_there = |chain: &VenueKind<'_>| return chain.worlds().any(|world| return panel.is_region_shown(map, world));
    let search = panel.search.trim();
    let words = (!search.is_empty()).then(|| return SearchWords::new(search));
    let mut listed: Vec<VenueKind<'_>> = map.venues().filter(|chain| return panel.lets_venue_through_with(map, *chain, words.as_ref()) && is_there(chain)).collect();
    gather(&mut listed, heading_of);
    return listed;
}

fn heading_of(chain: &VenueKind<'_>) -> Option<String>
{
    return chain.places.spec.listed_under.clone();
}

pub(super) fn venue_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let listed = listed_venues(panel, map);
    if listed.is_empty()
    {
        ui.add_space(theme::BODY_SIZE);
        ui.vertical_centered(|ui| {
            ui.label("None of these places has anything that fits the search and the filters.").explained(&hints::NO_VENUE);
        });
        return None;
    }
    head(ui, panel, map, &listed);
    let mut action = None;
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_venues").auto_shrink([false, false]).min_scrolled_height(0.0);
    let drawn = rows.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let is_long = listed.len() > FOLDED_FROM && panel.search.trim().is_empty();
        for (at, of_one) in listed.chunk_by(|one, other| return heading_of(one) == heading_of(other)).enumerate()
        {
            let name = of_one.first().and_then(heading_of);
            // What is searched for is never folded away.
            let is_open = !is_long || name.as_ref().is_none_or(|name| return panel.is_heading_open(name, at == 0 && of_one.len() <= FEW_KINDS));
            if let Some(heading) = name
            {
                let is_for_sale = of_one.iter().any(|chain| return chain.left().any(|item| return item.can_be_done_now()));
                ui.horizontal(|ui| {
                    if heading_name(ui, &heading, of_one, is_long.then_some(is_open))
                    {
                        panel.turn_heading(&heading, !is_open);
                    }
                    if is_for_sale && ui.link(egui::RichText::new(hints::SHOPPING_ROUTE.name).size(theme::SMALL_SIZE)).explained(&hints::SHOPPING_ROUTE).clicked()
                    {
                        action = Some(MapAction::PlanShopping);
                    }
                    eye_for(ui, panel, of_one, [&hints::SHOW_HEADING, &hints::HIDE_HEADING]);
                });
            }
            if !is_open
            {
                let names: Vec<&str> = of_one.iter().map(|chain| return chain.name()).collect();
                ui.add(egui::Label::new(theme::muted(ui, names.join(", ")).color(colors(ui).faint)).truncate()).explained(&hints::VENUE_FOLDED);
            }
            for chain in of_one.iter().filter(|_| return is_open)
            {
                action = venue_row(ui, panel, map, *chain).or(action.take());
            }
            ui.add_space(6.0);
        }
    });
    fade_ends(ui, &drawn);
    return action;
}

/// The name of a heading with how many kinds are below it, and before it the mark that folds
/// them, where the list is long. Returns whether it was clicked.
fn heading_name(ui: &mut egui::Ui, name: &str, kinds: &[VenueKind<'_>], is_open: Option<bool>) -> bool
{
    let ink = colors(ui).muted;
    let words = ui.painter().layout_no_wrap(name.to_string(), theme::strong_font(ui.style(), theme::SMALL_SIZE), ink);
    let count = ui.painter().layout_no_wrap(kinds.len().to_string(), egui::FontId::proportional(theme::TINY_SIZE), colors(ui).faint);
    let mark = if is_open.is_some() { 16.0 } else { 0.0 };
    let width = mark + words.size().x + 6.0 + count.size().x;
    let sense = if is_open.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
    let (row, response) = ui.allocate_exact_size(vec2(width, HEADING_HEIGHT), sense);
    let middle = row.center().y;
    let near = ui.ctx().animate_bool(response.id.with("near"), is_open.is_some() && (response.hovered() || response.has_focus()));
    let ink = theme::mixed(ink, colors(ui).text, near);
    if let Some(is_open) = is_open
    {
        response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, name));
        let openness = ui.ctx().animate_bool(egui::Id::new(("map_places_heading", name)), is_open);
        paint_fold_mark(ui.painter(), pos2(row.left() + 6.0, middle), openness, ink);
    }
    let count_at = row.left() + mark + words.size().x + 6.0;
    let (words_height, count_height) = (words.size().y, count.size().y);
    ui.painter().galley_with_override_text_color(pos2(row.left() + mark, middle - words_height / 2.0), words, ink);
    ui.painter().galley(pos2(count_at, middle - count_height / 2.0 + 0.5), count, ink);
    let is_clicked = response.clicked();
    let now = match is_open
    {
        Some(true) => "A click folds it",
        Some(false) => "A click unfolds it",
        None => "",
    };
    response.explained(hints::VENUE_HEADING.named(name).now(now));
    return is_clicked;
}

/// How many there are, and the eye for all of them.
fn head(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, listed: &[VenueKind<'_>])
{
    let places: usize = listed.iter().map(|chain| return chain.worlds().count()).sum();
    ui.horizontal(|ui| {
        let names = if listed.len() == 1 { "1 name".to_string() } else { format!("{} names", listed.len()) };
        ui.label(theme::muted(ui, format!("{names}, {places} on the map"))).explained(&hints::VENUE_COUNT);
        let every: Vec<VenueKind<'_>> = map.venues().collect();
        eye_for(ui, panel, &every, [&hints::SHOW_VENUES, &hints::HIDE_VENUES]);
    });
}

/// The eye at the end of a line that switches all of these kinds: on while one of them is
/// off.
fn eye_for(ui: &mut egui::Ui, panel: &mut MapPanelState, kinds: &[VenueKind<'_>], [show, hide]: [&'static Hint; 2])
{
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let is_any_off = kinds.iter().any(|kind| return panel.is_venue_off(*kind));
        let (icon, hint) = if is_any_off { (Icon::EyeOff, show) } else { (Icon::Eye, hide) };
        if icon_toggle(ui, icon, hint, is_any_off).clicked()
        {
            kinds.iter().for_each(|kind| panel.switch_venue(*kind, is_any_off));
        }
    });
}

/// How much can be bought in these shops now, and what that costs: `26 to buy`, `$3,495`.
pub(in super::super) fn to_buy(chain: VenueKind<'_>) -> Vec<String>
{
    let now: Vec<&MapMarker> = chain.left().filter(|item| return item.can_be_done_now()).collect();
    if now.is_empty()
    {
        return Vec::new();
    }
    let prices = now.iter().filter_map(|item| return Some((item.standing.as_ref()?.facts.price.as_ref()?, true)));
    let costs = ShoppingList::of(prices).map(|list| return list.sum_in_words());
    return std::iter::once(format!("{} to buy", thousands(now.len()))).chain(costs).collect();
}

/// What stands beside the name: how much of it can be bought now, where the game tells.
fn beside(chain: VenueKind<'_>) -> Beside<'static>
{
    let tells_when = chain.left().any(|item| return item.standing.is_some());
    return match standing_of(chain)
    {
        Standing::Later => Beside::Lock,
        Standing::InVain => Beside::Word(Standing::InVain.word()),
        Standing::Open if tells_when => Beside::Count(chain.left().filter(|item| return item.can_be_done_now()).count(), NOW),
        _ => Beside::Nothing,
    };
}

pub(super) fn venue_row(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, chain: VenueKind<'_>) -> Option<MapAction>
{
    let id = chain.id();
    let is_shown = !panel.is_venue_off(chain);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, chain.name()));
    if !ui.is_rect_visible(row)
    {
        return None;
    }
    let is_near = ui.rect_contains_pointer(row) || response.has_focus();
    let colors = colors(ui);
    let is_open = panel.selected_venue(map).is_some_and(|(open, _)| return open.id() == id);
    if is_open || panel.under_pointer.iter().any(|key| return key.category == id)
    {
        light_row(ui, row);
    }
    if is_near
    {
        ui.painter().rect_filled(row, egui::CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
        panel.pointed_category = Some(id.clone());
    }
    let inner = row.shrink2(vec2(8.0, 5.0));
    let mut painter = ui.painter().clone();
    if !is_shown
    {
        painter.set_opacity(0.42);
    }
    let (done, total) = (chain.venue.done(), chain.venue.goods.len());
    let tile = Rect::from_center_size(pos2(inner.left() + TILE_SIDE / 2.0, row.center().y), Vec2::splat(TILE_SIDE));
    let look = look_of_places(map, chain);
    match standing_of(chain)
    {
        Standing::Done => look.paint_done_tile(ui, tile),
        Standing::Later | Standing::Missed => look.paint_later_tile(ui, tile),
        _ => look.paint_tile(&painter, tile),
    }
    let eye = Rect::from_x_y_ranges(inner.right() - EYE_ROOM..=row.right(), row.y_range());
    let is_on_eye = ui.rect_contains_pointer(eye);
    if is_near || !is_shown
    {
        let icon = if is_shown { Icon::Eye } else { Icon::EyeOff };
        let ink = if is_on_eye { colors.text } else if is_near { colors.muted } else { colors.faint };
        icon.paint(ui.painter(), pos2(inner.right() - 8.0, row.center().y), 16.0, ink);
    }
    let only = Rect::from_center_size(pos2(eye.left() - ONLY_ROOM / 2.0, row.center().y), vec2(ONLY_ROOM, 24.0));
    let right = match (is_near, is_shown)
    {
        (true, _) => only.left() - 6.0,
        (false, true) => inner.right(),
        (false, false) => eye.left(),
    };
    let room = Rect::from_x_y_ranges(tile.right() + 10.0..=right, row.y_range());
    if total == 0
    {
        let words = shortened_line(ui, chain.name(), room.width(), colors.text);
        let nearest = map.away_from_nearest(chain).and_then(|away| return length_in_words(map, away));
        let told = [nearest, Some(count_in_words(panel, chain))].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
        let count = shortened_line(ui, &told, room.width(), colors.muted);
        let top = row.center().y - (words.size().y + count.size().y) / 2.0;
        painter.galley(pos2(room.left(), top + words.size().y), count, colors.muted);
        painter.galley(pos2(room.left(), top), words, colors.text);
    }
    else
    {
        let tally = Tally { done, missing: total.saturating_sub(done), unsure: 0, total };
        tally_line(ui, &painter, room, chain.name(), &tally, beside(chain), if is_near { colors.pressed } else { colors.line });
    }
    if is_near && only_button(ui, only, &hints::VENUE_ONLY).clicked()
    {
        panel.hidden_categories = map.categories_but(&[id]);
        return None;
    }
    said_beside(&response, None, hints::VENUE_ROW.named(chain.name()).now(in_words(map, chain, is_shown)));
    if response.clicked() && is_on_eye
    {
        panel.switch_venue(chain, !is_shown);
        return None;
    }
    return response.clicked().then(|| return MapAction::ShowVenues(chain.name().to_string()));
}

/// `22 on the map`, or of a search that finds single ones `3 of 22 fit`.
fn count_in_words(panel: &MapPanelState, chain: VenueKind<'_>) -> String
{
    let all = chain.places.places.len();
    let fitting = panel.fitting_spots(chain).count();
    let search = panel.search.trim();
    let is_named = search.is_empty() || SearchWords::new(search).are_in(chain.name());
    return if fitting == 0 || is_named { format!("{all} on the map") } else { format!("{fitting} of {all} fit") };
}

/// What there is to say of a shop at this moment.
pub(super) fn in_words(map: &ShownMap, chain: VenueKind<'_>, is_shown: bool) -> String
{
    let left = chain.left().count();
    let has_goods = !chain.venue.goods.is_empty();
    let so_far = match (left, chain.venue.done())
    {
        (0, _) => "Everything that is to be had there is done. ".to_string(),
        (left, 0) => format!("{left} things to get there. "),
        (left, done) => format!("{done} done, {left} left. "),
    };
    let so_far = if has_goods { so_far } else { String::new() };
    let places = chain.worlds().count();
    let nearest = map.by_distance(chain).first().and_then(|(_, world, _)| return map.model.district_at(*world));
    let place = match (places, nearest)
    {
        (1, Some(district)) => format!("There is one, in {district}"),
        (_, Some(district)) => format!("There are {places}, the nearest in {district}"),
        (1, None) => "There is one".to_string(),
        (_, None) => format!("There are {places}"),
    };
    let hidden = if is_shown { "" } else { ". Its marks are hidden" };
    return format!("{so_far}{place}{hidden}");
}

/// The shops that a search finds, above the markers that it finds. Returns how many there
/// are as well.
pub(super) fn found_venues(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> (usize, Option<MapAction>)
{
    if panel.search.trim().is_empty()
    {
        return (0, None);
    }
    let found = listed_venues(panel, map);
    let mut action = None;
    if !found.is_empty()
    {
        ui.label(theme::muted(ui, "Places that fit")).explained(&hints::VENUE_FOUND);
    }
    for chain in found.iter().take(MOST_FOUND)
    {
        action = venue_row(ui, panel, map, *chain).or(action.take());
    }
    if !found.is_empty()
    {
        ui.add_space(6.0);
    }
    return (found.len(), action);
}

/// How far the shop is, as the bar of its row has it.
pub(super) fn share_done(chain: VenueKind<'_>) -> f32
{
    return share_of(chain.venue.done(), chain.venue.goods.len());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{sample_doors, sample_venues};
    use crate::capabilities::world_map::MarkerState;

    #[test]
    fn a_shop_says_what_is_left_and_how_many_there_are()
    {
        let mut map = sample_venues();
        let said = |map: &ShownMap, is_shown: bool| return in_words(map, map.venues().next().expect("a shop"), is_shown);
        assert_eq!(said(&map, true), "1 done, 1 left. There are 2");
        assert_eq!(said(&map, false), "1 done, 1 left. There are 2. Its marks are hidden");
        for shop in &mut map.model.venues
        {
            shop.goods.iter_mut().for_each(|item| item.state = MarkerState::Done);
        }
        assert!(said(&map, true).starts_with("Everything"));
    }

    #[test]
    fn a_kind_that_serves_nothing_says_how_many_there_are_or_fit()
    {
        let map = sample_doors();
        let said = |search: &str| {
            let mut panel = MapPanelState::default();
            panel.search = search.to_string();
            return count_in_words(&panel, map.venues().next().expect("the doors"));
        };
        assert_eq!([said(""), said("entrances"), said("track")], ["2 on the map", "2 on the map", "1 of 2 fit"]);
    }

    #[test]
    fn a_heading_that_comes_again_is_told_once()
    {
        let mut kinds = [("Shops", "Binco"), ("Services", "Hospitals"), ("Shops", "Zip"), ("", "Alone"), ("Services", "Toll booths")];
        gather(&mut kinds, |(heading, _)| return Some((*heading).to_string()).filter(|heading| return !heading.is_empty()));
        assert_eq!(kinds.map(|(_, name)| return name), ["Binco", "Zip", "Hospitals", "Toll booths", "Alone"], "each group in its own order");
    }

    #[test]
    fn the_list_has_what_the_filters_let_through_switched_off_or_not()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        panel.only_missing = true;
        panel.hidden_categories.extend(map.venues().map(VenueKind::id));
        assert_eq!(listed_venues(&panel, &map).len(), 1);
        panel.search = "nobody sells this".to_string();
        assert!(listed_venues(&panel, &map).is_empty());
    }
}
