//! The card of a shop: what is still to get there, which other shops have the same, and the
//! ways on from it.

use eframe::egui::{self, Rect, pos2, vec2};
use super::MapAction;
use super::floating_windows::VENUE_CARD;
use super::marker_card::{CARD_MARGIN, CARD_WIDTH, card_head};
use super::venue_list::share_done;
use super::venue_marks::{VenueSpot, look_of_places, standing_of};
use super::hover_card::click_line;
use super::super::cards::floating_frame;
use super::super::chips::badge;
use super::super::compact_text::as_sentence;
use super::super::fact_table::explained_table;
use super::super::hint::Explained;
use super::super::hints::venues as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::progress_marks::paint_bar;
use super::super::scroll_fade::show_faded_in_card;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{VenueKind, ShownMap};
use crate::capabilities::progress::{Availability, Price, ShoppingList};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::measures::distance_in_words;

const TILE_SIDE: f32 = 36.0;
const GOODS_HEIGHT: f32 = 21.0;

/// So much of what is left, and so many other places, are named before the card is asked
/// for the rest.
const FIRST_GOODS: usize = 8;
const FIRST_OTHERS: usize = 4;
const NAMED_AT_POINTER: usize = 4;

/// What the frame takes above and below the rows, and the least that they get.
const FRAME_ROOM: f32 = 30.0;
const LEAST_HEIGHT: f32 = 120.0;

pub(super) fn venue_card(ui: &egui::Ui, canvas: Rect, map: &ShownMap, (chain, index): (VenueKind<'_>, usize)) -> Option<MapAction>
{
    let corner = pos2(super::view_controls::right_of_cards(canvas), canvas.top() + CARD_MARGIN);
    let height = (canvas.height() - 2.0 * CARD_MARGIN - FRAME_ROOM).max(LEAST_HEIGHT);
    let shown = egui::Area::new(egui::Id::new(VENUE_CARD)).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner).show(ui.ctx(), |ui| {
        let frame = floating_frame(ui).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            ui.set_max_height(height);
            let rows = egui::ScrollArea::vertical().id_salt("map_venue_rows").max_height(height);
            return show_faded_in_card(ui, rows, |ui| return card_rows(ui, map, chain, index)).inner;
        });
        return frame.inner;
    });
    return shown.inner;
}

fn card_rows(ui: &mut egui::Ui, map: &ShownMap, chain: VenueKind<'_>, index: usize) -> Option<MapAction>
{
    let mut action = None;
    let world = chain.worlds().nth(index)?;
    let tile = |ui: &mut egui::Ui| {
        look_of_places(map, chain).tile(ui, TILE_SIDE).explained(&hints::VENUE_CARD);
    };
    let (title, place) = titles(map, chain, index);
    if card_head(ui, tile, hints::VENUE_CARD.named(title), hints::VENUE_PLACE.named(place))
    {
        action = Some(MapAction::Deselect);
    }
    ui.add_space(4.0);
    let left: Vec<&MapMarker> = chain.left().collect();
    if chain.venue.goods.is_empty()
    {
        what_is_there(ui, chain, index);
    }
    else
    {
        how_far(ui, chain, left.len());
    }
    let standing = standing_of(chain);
    if let Some(first) = left.first().filter(|_| return matches!(standing, Standing::Later | Standing::Missed))
        && let Some(standing) = &first.standing
        && let Some(name) = explained_table(ui, standing, |name| return map.model.markers.iter().filter(|marker| return marker.item_name == name).count() == 1)
    {
        action = Some(MapAction::GoToName(name));
    }
    goods(ui, chain, &left);
    action = others(ui, map, chain, index).or(action.take());
    let own_note = chain.told_of(index).1.filter(|_| return !chain.venue.goods.is_empty());
    for note in own_note.into_iter().chain(chain.places.spec.note.as_deref())
    {
        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::muted(ui, note)).wrap());
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let has_list = !chain.venue.goods.is_empty();
        if has_list && labeled_button(ui, Icon::Completion, hints::VENUE_IN_LIST.name, Weight::Plain).explained(&hints::VENUE_IN_LIST).clicked()
        {
            action = Some(MapAction::ListCategory(chain.category().to_string()));
        }
        if labeled_button(ui, Icon::Route, hints::VENUE_ROUTE.name, Weight::Plain).explained(&hints::VENUE_ROUTE).clicked()
        {
            action = Some(MapAction::PlanRoute(Some(world)));
        }
        if map.has_world() && labeled_button(ui, Icon::Block, hints::VENUE_LOOK_INSIDE.name, Weight::Plain).explained(&hints::VENUE_LOOK_INSIDE).clicked()
        {
            action = Some(MapAction::SeeSpot(world));
        }
    });
    return action;
}

/// `Ganton, Los Santos`.
fn place_in_words(map: &ShownMap, world: [f64; 2]) -> String
{
    let [x, y] = world;
    let names = [map.model.district_at(world), map.model.region_at(world)];
    let mut names: Vec<&str> = names.into_iter().flatten().collect();
    names.dedup();
    return if names.is_empty() { format!("{x:.0}, {y:.0}") } else { names.join(", ") };
}

/// What stands large on the card, and below it. A shop has the name of its chain. Of a door
/// or a pickup its own name says more than what kind of place it is.
fn titles(map: &ShownMap, chain: VenueKind<'_>, index: usize) -> (String, String)
{
    let own_name = chain.told_of(index).0.filter(|_| return chain.venue.goods.is_empty());
    let Some(name) = own_name else
    {
        return (chain.name().to_string(), spot_in_words(map, chain, index));
    };
    let place = chain.worlds().nth(index).map(|world| return place_in_words(map, world)).unwrap_or_default();
    return (name.to_string(), format!("{} \u{b7} {place}", chain.name()));
}

/// The same behind the name of this one, where it has one.
fn spot_in_words(map: &ShownMap, chain: VenueKind<'_>, index: usize) -> String
{
    let place = chain.worlds().nth(index).map(|world| return place_in_words(map, world));
    let name = chain.told_of(index).0.map(str::to_string);
    return [name, place].into_iter().flatten().collect::<Vec<String>>().join(" \u{b7} ");
}

/// What is said of this door or pickup alone, and what else of its kind lies beside it.
fn what_is_there(ui: &mut egui::Ui, chain: VenueKind<'_>, index: usize)
{
    if let Some(note) = chain.told_of(index).1
    {
        ui.add(egui::Label::new(note).wrap());
    }
    if let Some(beside) = beside_in_words(chain, index)
    {
        ui.add(egui::Label::new(beside).wrap()).explained(&hints::VENUE_BESIDE);
    }
}

/// `Also here: Sniper rifle, Grenades`.
fn beside_in_words(chain: VenueKind<'_>, index: usize) -> Option<String>
{
    let mut names: Vec<&str> = chain.beside(index).filter_map(|other| return chain.told_of(other).0).collect();
    names.dedup();
    return (!names.is_empty()).then(|| return format!("Also here: {}", names.join(", ")));
}

/// How much of what it sells is done: in words, and as a bar.
fn how_far(ui: &mut egui::Ui, chain: VenueKind<'_>, left: usize)
{
    let colors = colors(ui);
    let (done, total) = (chain.venue.done(), chain.venue.goods.len());
    let standing = standing_of(chain);
    let word = match (standing, left)
    {
        (Standing::Done, _) => "all done".to_string(),
        (Standing::Later, _) => Standing::Later.word().to_string(),
        (_, left) => format!("{left} left"),
    };
    let line = ui.horizontal(|ui| {
        badge(ui, &word, standing.color());
        ui.label(theme::muted(ui, format!("{done} of {total}")));
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
        paint_bar(ui.painter(), bar, share_done(chain), [colors.done, colors.line]);
    });
    line.response.explained(if left == 0 { &hints::VENUE_DONE } else { &hints::VENUE_LEFT });
    let prices = chain.left().filter_map(|item| {
        let standing = item.standing.as_ref().filter(|standing| return !matches!(standing.availability, Availability::Missed { .. }))?;
        return Some((standing.facts.price.as_ref()?, matches!(standing.availability, Availability::Now { .. })));
    });
    if let Some(list) = ShoppingList::of(prices)
    {
        let words = egui::Label::new(theme::muted(ui, as_sentence(&list.in_words()))).wrap();
        ui.add(words).explained(&hints::VENUE_COSTS);
    }
}

/// Every thing by its name without that of the shop.
fn name_in(chain: VenueKind<'_>, item: &MapMarker) -> String
{
    let of_shop = item.item_name.split_once(": ").filter(|(beginning, _)| return *beginning == chain.name());
    return of_shop.map_or(item.item_name.as_str(), |(_, name)| return name).to_string();
}

fn goods(ui: &mut egui::Ui, chain: VenueKind<'_>, left: &[&MapMarker])
{
    if left.is_empty()
    {
        return;
    }
    ui.add_space(4.0);
    ui.label(theme::strong(ui, hints::VENUE_LEFT.name, theme::SMALL_SIZE)).explained(&hints::VENUE_LEFT);
    let open_id = egui::Id::new(("map_venue_goods", chain.name()));
    let is_whole = ui.data(|data| return data.get_temp::<bool>(open_id)).unwrap_or(false);
    // What can be bought now comes first.
    let (now, later): (Vec<&MapMarker>, Vec<&MapMarker>) = left.iter().partition(|item| return Standing::of(item) != Standing::Later);
    let listed: Vec<&MapMarker> = now.into_iter().chain(later).collect();
    let most = if is_whole { listed.len() } else { FIRST_GOODS };
    let are_all_later = listed.first().is_some_and(|item| return Standing::of(item) == Standing::Later);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for item in listed.iter().take(most)
        {
            let costs = item.standing.as_ref().and_then(|standing| return standing.facts.price.as_ref()).map(Price::costs_in_words);
            goods_row(ui, &name_in(chain, item), costs, Standing::of(item) == Standing::Later && !are_all_later);
        }
    });
    if listed.len() > FIRST_GOODS
    {
        let word = if is_whole { "Show fewer".to_string() } else { format!("and {} more", listed.len().saturating_sub(most)) };
        if ui.link(word).explained(&hints::VENUE_ALL_GOODS).clicked()
        {
            ui.data_mut(|data| data.insert_temp(open_id, !is_whole));
        }
    }
}

fn goods_row(ui: &mut egui::Ui, name: &str, costs: Option<String>, is_locked: bool)
{
    let colors = colors(ui);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), GOODS_HEIGHT), egui::Sense::hover());
    let sign = pos2(row.left() + 7.0, row.center().y);
    if is_locked
    {
        Icon::Lock.paint(ui.painter(), sign, 13.0, colors.faint);
    }
    else
    {
        ui.painter().circle_filled(sign, 2.5, colors.accent);
    }
    let ink = if is_locked { colors.muted } else { colors.text };
    let costs = costs.map(|costs| return ui.painter().layout_no_wrap(costs, egui::FontId::proportional(theme::SMALL_SIZE), colors.muted));
    let taken = costs.as_ref().map_or(0.0, |costs| return costs.size().x + 12.0);
    if let Some(costs) = costs
    {
        ui.painter().galley(pos2(row.right() - costs.size().x - 6.0, row.center().y - costs.size().y / 2.0), costs, colors.muted);
    }
    let words = super::category_list::shortened_line(ui, name, row.width() - 26.0 - taken, ink);
    ui.painter().galley(pos2(row.left() + 20.0, row.center().y - words.size().y / 2.0), words, ink);
}

/// The other shops of this name, the nearest first.
fn others(ui: &mut egui::Ui, map: &ShownMap, chain: VenueKind<'_>, index: usize) -> Option<MapAction>
{
    let others: Vec<(usize, [f64; 2], Option<f64>)> = map.by_distance(chain).into_iter().filter(|(other, _, _)| return *other != index).collect();
    if others.is_empty()
    {
        return None;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, hints::VENUE_OTHERS.name, theme::SMALL_SIZE)).explained(&hints::VENUE_OTHERS);
        ui.label(theme::muted(ui, others.len().to_string()));
    });
    let open_id = egui::Id::new(("map_venue_places", chain.name()));
    let is_whole = ui.data(|data| return data.get_temp::<bool>(open_id)).unwrap_or(false);
    let most = if is_whole { others.len() } else { FIRST_OTHERS };
    let mut action = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (other, _, away) in others.iter().take(most)
        {
            let away = away.and_then(|away| return distance_in_words(away, map.model.layout.routes.is_in_metres));
            let place = spot_in_words(map, chain, *other);
            if place_row(ui, &place, away.as_deref()).explained(hints::VENUE_OTHERS.named(place.as_str())).clicked()
            {
                action = Some(MapAction::GoToVenue(chain.key(*other)));
            }
        }
    });
    if others.len() > FIRST_OTHERS
    {
        let word = if is_whole { "Show fewer".to_string() } else { format!("and {} more", others.len().saturating_sub(most)) };
        if ui.link(word).explained(&hints::VENUE_OTHERS).clicked()
        {
            ui.data_mut(|data| data.insert_temp(open_id, !is_whole));
        }
    }
    return action;
}

fn place_row(ui: &mut egui::Ui, name: &str, away: Option<&str>) -> egui::Response
{
    let colors = colors(ui);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), GOODS_HEIGHT + 3.0), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if response.hovered() || response.has_focus()
    {
        ui.painter().rect_filled(row, egui::CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
    }
    Icon::Pin.paint(ui.painter(), pos2(row.left() + 9.0, row.center().y), 14.0, colors.muted);
    let away = away.map(|away| return ui.painter().layout_no_wrap(away.to_string(), egui::FontId::proportional(theme::SMALL_SIZE), colors.muted));
    let taken = away.as_ref().map_or(0.0, |away| return away.size().x + 12.0);
    let words = super::category_list::shortened_line(ui, name, row.width() - 26.0 - taken, colors.text);
    ui.painter().galley(pos2(row.left() + 20.0, row.center().y - words.size().y / 2.0), words, colors.text);
    if let Some(away) = away
    {
        ui.painter().galley(pos2(row.right() - away.size().x - 6.0, row.center().y - away.size().y / 2.0), away, colors.muted);
    }
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// What the pointer is told of a shop on the map.
pub(super) fn venue_hint(ui: &mut egui::Ui, map: &ShownMap, spot: &VenueSpot<'_>)
{
    let chain = spot.chain;
    let standing = standing_of(chain);
    let (title, place) = titles(map, chain, spot.index);
    ui.horizontal(|ui| {
        look_of_places(map, chain).tile(ui, 24.0);
        ui.label(theme::strong(ui, title, theme::SUBTITLE_SIZE));
    });
    if chain.venue.goods.is_empty()
    {
        ui.label(theme::muted(ui, place));
        what_is_there(ui, chain, spot.index);
        click_line(ui, "A click opens its card, with the others of its kind.");
        return;
    }
    let left: Vec<&MapMarker> = chain.left().collect();
    ui.horizontal(|ui| {
        let word = match standing
        {
            Standing::Done => "all done".to_string(),
            Standing::Later => standing.word().to_string(),
            _ => format!("{} left", left.len()),
        };
        badge(ui, &word, standing.color());
        ui.label(theme::muted(ui, spot_in_words(map, chain, spot.index)));
    });
    let named = left.iter().take(NAMED_AT_POINTER);
    for item in named
    {
        ui.label(format!("\u{b7} {}", name_in(chain, item)));
    }
    if left.len() > NAMED_AT_POINTER
    {
        ui.label(theme::muted(ui, format!("and {} more", left.len().saturating_sub(NAMED_AT_POINTER))));
    }
    click_line(ui, "A click opens its card, with everything that is left there.");
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{sample_doors, sample_venues};
    use crate::capabilities::world_map::useful_places::UsefulPlace;

    #[test]
    fn a_door_with_a_name_has_it_before_its_kind_and_a_shop_the_name_of_its_chain()
    {
        let title = |map: &ShownMap, index: usize| return titles(map, map.venues().next().expect("a kind"), index).0;
        let doors = sample_doors();
        assert_eq!([title(&doors, 0), title(&doors, 1)], ["Entrances", "Inside Track"]);
        assert!(titles(&doors, doors.venues().next().expect("the doors"), 1).1.starts_with("Entrances \u{b7} "));
        assert_eq!(title(&sample_venues(), 0), "Hats");
    }

    #[test]
    fn what_lies_beside_it_is_named_and_what_is_far_away_is_not()
    {
        let mut map = sample_doors();
        let kinds = &mut std::sync::Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map").useful_places;
        let places = &mut kinds.first_mut().expect("the doors").places;
        let first = places.first().expect("a door").clone();
        let [x, y] = first.world;
        for (away, name) in [(3.0, "Grenades"), (4.0, "Knife"), (60.0, "Shovel")]
        {
            places.push(UsefulPlace { name: Some(name.to_string()), ..UsefulPlace::at([x + away, y], None) });
        }
        let chain = map.venues().next().expect("the doors");
        assert_eq!(beside_in_words(chain, 0).as_deref(), Some("Also here: Grenades, Knife"));
        assert_eq!(beside_in_words(chain, 4), None);
    }

    #[test]
    fn in_a_shop_its_goods_have_no_need_of_its_name()
    {
        let mut map = sample_venues();
        for (item, name) in map.model.venues.iter_mut().flat_map(|shop| return &mut shop.goods).zip(["Hats: Top hat", "Alien: Scoop"])
        {
            item.item_name = name.to_string();
        }
        let chain = map.venues().next().expect("a shop");
        let names: Vec<String> = chain.venue.goods.iter().map(|item| return name_in(chain, item)).collect();
        assert_eq!(names, ["Top hat", "Alien: Scoop"]);
    }
}
